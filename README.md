# spin2aes67 – Entwicklungsstand 0.1

Experimenteller statischer Sender für einen Music-Assistant-Player. Kein getestetes Release.
Die Software ist für einen separaten Test mit einer Riedel UIC-II im AES67-Modus gedacht.
Dante bleibt ein anderes Projekt und wird hier nicht gestartet.

## Testprofil

|Parameter|Wert|
|---|---|
|PTPv2|Domain 0, virtueller Statime-Takt, nur Follower|
|LAN|end0, erste globale IPv4-Adresse|
|Multicast|239.69.1.1, UDP 5004, TTL 1, Payload Type 96|
|PCM|L24, 48 kHz, L/R, 48 Frames je 1 ms|
|RTP|300 Byte inkl. 12 Byte Header, Zeitstempelschritt 48|
|Sendspin|Artist AES67, ws://127.0.0.1:8927/sendspin|

Gruppe und Port vor dem Start auf freie Belegung prüfen. In config.yaml stehen die Vorgaben.
Keine automatische Ankündigung und keine Empfängererkennung. Der Sender sendet bei vorhandenem Takt auch in Pausen Stille.
Der PTP-Socket liegt im Container unter /run/aes67/clock. Ein zweiter PTP-Dienst im Host-Netz kann trotz separatem Socket um UDP 319/320 konkurrieren. Zunächst auf separatem Testhost mit gültigem PTPv2-Leader testen. Keinen laufenden Dante-Port umstellen.

## Prüfen

1. Im Projektordner unter Linux mit C-Compiler und Python 3 den Befehl `python3 test_packet.py` ausführen. Er prüft den echten C-Encoder mit 1000 Vektoren inklusive Stille, Extremwerten und Wraparound.
2. `docker build -t spin2aes67:test .` lädt die usrvclock-Quelle über das Inferno-Submodul, führt die Rust-Tests aus und baut Statime. Netzwerkzugriff auf GitHub, GitLab und crates.io erforderlich. Die CI prüft beide Architekturen ohne Veröffentlichung. Die Statime-Branch und Cargo-Auflösung sind noch nicht eingefroren.
3. Für einen isolierten Probelauf options aus config.yaml als JSON in einem Testverzeichnis data/options.json ablegen. Bei separatem Rechner die Sendspin-URL anpassen. Mit `docker run --rm --network host -v "$PWD/data:/data" spin2aes67:test` starten. Alternativ nach erfolgreicher Prüfung als lokales HA-Add-on im Ordner /addons/spin2aes67 mit manuellem Start bauen.
4. Statime muss als Follower laufen. Bei Bindefehlern, Master-Rolle oder fehlender Synchronisation stoppen. Auf einen fortlaufenden RTP-Strom prüfen. Das Vorhandensein eines Clock-Overlays beweist keinen PTP-Lock. Bei mehr als drei Sekunden ohne Overlay-Update stoppt die Ausgabe.
5. UIC auf obige Werte konfigurieren. Mit niedrigem Pegel und getrennten L/R-Signalen prüfen. Pause, Wiederanlauf, fehlende Pakete und verspätete Sendezeitpunkte über mindestens 30 Minuten prüfen. Bei `missed ... packet deadlines` die Taktung und CPU-Last untersuchen.

## Herkunft und Grenzen

Abgeleitet von https://github.com/salanki/spin2dante (Stand des Abrufs 15.12.2026).
Sendspin-Bridge, Gain, Zustand und Metriken stammen aus dem dortigen Rust-Projekt. Der Dante-Geräteserver wurde durch einen eigenen Ringpuffer und statischen RTP-Sender in src/aes.rs und src/packet.c ersetzt. Lizenztexte und ursprünglicher Lizenzhinweis liegen bei. Kein Anspruch auf AES67- oder ST-2110-Konformität. Der Pakettest prüft weder Scheduling noch PTP noch die Riedel-Hardware.

### 0.1.1

Der RTP-Sendethread fordert unter Linux SCHED_RR mit Priorität 20 an.
Bei kurzer Verspätung holt er bis zu fünf Pakete mit ihren ursprünglichen
Zeitstempeln nach. Bei größeren Verzögerungen springt er auf die aktuelle
PTP-Zeit und protokolliert die Lücke. Die Empfangspufferung muss die
tatsächliche Verzögerung abdecken.
