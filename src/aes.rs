//! Experimental 1 ms L24 RTP transmitter. Requires a separate PTPv2 overlay.

use std::{env,net::{Ipv4Addr, SocketAddrV4,UdpSocket},sync::{Arc,atomic::{AtomicUsize,AtomicBool,Ordering::*}},thread,time::{Instant,Duration}};
use parking_lot::Mutex;
pub type Sample=i32;
#[derive(Clone)]
pub struct Ring(Arc<Mutex<Vec<(usize,Sample)>>>);
impl Ring {
    pub fn write_from_at(&mut self, pos:usize, values:impl Iterator<Item=Sample>){
        let mut v=self.0.lock();
        let n=v.len();
        for (i,s) in values.enumerate(){
            let t=pos.wrapping_add(i);
            v[t%n]=(t,s);
        }
    }
    fn read(&self,pos:usize,ch:usize,pcm:&mut [i32;96]){
        let v=self.0.lock();
        for i in 0..48 {
            let t=pos+i;
            let (tag,s)=v[t%v.len()];
            pcm[2*i+ch]=if tag==t {s} else {0};
        }
    }
}
pub struct ReadPositionSnapshot(Mutex<Option<(usize,Instant)>>);
impl ReadPositionSnapshot {
    pub fn new()->Self{Self(Mutex::new(None))}
    pub fn try_read(&self)->Option<(usize,Instant)>{*self.0.try_lock()?}
}
extern "C" {
    fn request_tx_priority() -> i32;
    fn packet(out:*mut u8,pcm:*const i32,ms:u64,seq:u16,ssrc:u32,pt:u8);
}
pub struct Sender(Arc<AtomicBool>,Option<thread::JoinHandle<()>>);
impl Drop for Sender {
    fn drop(&mut self){
        self.0.store(true,Release);
        if let Some(t)=self.1.take(){let _=t.join();}
    }
}
// Recover small scheduling delays inside a receiver jitter buffer, without
// replaying arbitrary amounts of stale audio after a long pause.
fn due_slot(next: u64, now: u64) -> u64 {
    if now.saturating_sub(next) > 5 { now } else { next }
}

#[test]
fn bounded_catch_up() {
    assert_eq!(due_slot(101, 100), 101);
    assert_eq!(due_slot(101, 106), 101);
    assert_eq!(due_slot(101, 107), 107);
    let mut next = 99;
    for now in [99, 102, 102, 102, 103] {
        assert_eq!(due_slot(next, now), next);
        next += 1;
    }
}

impl Sender {
    pub fn start(n:usize,pos:Arc<AtomicUsize>,snap:Arc<ReadPositionSnapshot>)->(Self,Vec<Ring>){
        let ip:Ipv4Addr=env::var("SOURCE_IP").expect("SOURCE_IP").parse().unwrap();
        let dst:SocketAddrV4=env::var("DEST").expect("DEST").parse().unwrap();
        assert!(dst.ip().is_multicast() && dst.port()!=0 && !ip.is_unspecified());
        let pt:u8=env::var("PT").unwrap_or("96".into()).parse().unwrap();
        assert!((96..=127).contains(&pt));
        let sock=UdpSocket::bind((ip,0)).unwrap();
        socket2::SockRef::from(&sock).set_multicast_if_v4(&ip).unwrap();
        sock.set_multicast_ttl_v4(1).unwrap();
        sock.set_nonblocking(true).unwrap();
        let path=env::var("CLOCK_PATH").unwrap_or("/run/aes67/clock".into());
        let client=usrvclock::AsyncClient::start(path.into(),Box::new(|e|log::warn!("clock: {e:?}")));
        let mut rx=client.subscribe();
        let rings:Vec<_>=(0..2).map(|_|Ring(Arc::new(Mutex::new(vec![(usize::MAX,0);n])))).collect();
        let read=rings.clone();
        let stop=Arc::new(AtomicBool::new(false));
        let quit=stop.clone();
        let task=thread::spawn(move || {
            let _client=client;
            // Only the packet sender requests round-robin scheduling.
            if unsafe { request_tx_priority() } != 0 {
                log::warn!("TX priority unavailable: {}", std::io::Error::last_os_error());
            } else {
                log::info!("TX thread running SCHED_RR at priority 20");
            }
            let mut last_update=Instant::now();
            let mut next=0u64;
            let mut pcm=[0i32;96];
            let mut out=[0u8;300];
            let seed=std::fs::File::open("/dev/urandom").unwrap();
            let mut random=[0u8;6];
            std::io::Read::read_exact(&mut &seed,&mut random).unwrap();
            let ssrc=u32::from_be_bytes(random[..4].try_into().unwrap());
            let mut seq=u16::from_be_bytes([random[4],random[5]]);
            while !quit.load(Acquire){
                let changed=rx.has_changed().unwrap_or(false);
                if changed {last_update=Instant::now();}
                let overlay=rx.borrow_and_update().clone();
                let now=overlay.filter(|_|last_update.elapsed()<Duration::from_secs(3))
                    .map(|c|c.now_ns() as u64);
                let Some(ns)=now else {
                    if next!=0 { log::warn!("PTP update lost, stopping RTP"); }
                    next=0;
                    pos.store(usize::MAX,Release);
                    *snap.0.lock()=None;
                    thread::sleep(Duration::from_millis(5));continue;
                };
                let ms=ns/1_000_000;
                if next==0 || ms.abs_diff(next)>100 {
                    log::info!("aligning RTP to PTP, destination {dst}");
                    next=ms+1;
                }
                if ms<next {
                    thread::sleep(Duration::from_nanos((next*1_000_000-ns).min(1_000_000)));continue;
                }
                if due_slot(next, ms) != next {
                    log::warn!("missed {} packet deadlines",ms-next);
                    next=ms;
                }
                let t=(next*48) as usize;
                let instant=Instant::now()-Duration::from_nanos(ns-next*1_000_000);
                for ch in 0..2 {read[ch].read(t,ch,&mut pcm);}
                pos.store(t,Release);
                *snap.0.lock()=Some((t,instant));
                // Fixed lengths match packet.c. The encoder reads 96 i32s and writes 300 bytes.
                unsafe {packet(out.as_mut_ptr(),pcm.as_ptr(),next,seq,ssrc,pt);}
                match sock.send_to(&out,dst){
                    Ok(_)=>seq=seq.wrapping_add(1),
                    Err(e)=>log::warn!("send: {e}"),
                }
                next+=1;
            }
        });
        (Self(stop,Some(task)),rings)
    }
}
