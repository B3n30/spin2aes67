FROM rust:1-bookworm AS build
RUN apt-get update && apt-get install -y --no-install-recommends libasound2-dev pkg-config
WORKDIR /work
RUN git clone https://github.com/salanki/inferno.git vendor && cd vendor && git checkout 5b1c9d1 && git submodule update --init usrvclock-rs
COPY Cargo.toml build.rs ./
COPY src src
RUN cargo test && cargo build --release
RUN git clone --recursive --branch inferno-dev https://github.com/teodly/statime.git /ptp && cd /ptp && cargo build --release -p statime-linux
FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends jq iproute2 ca-certificates libasound2 && rm -rf /var/lib/apt/lists/*
COPY --from=build /work/target/release/spin2aes67 /usr/local/bin/
COPY --from=build /ptp/target/release/statime /usr/local/bin/
COPY statime.toml /etc/statime.toml
COPY start.sh /start.sh
ENTRYPOINT ["/bin/bash","/start.sh"]
