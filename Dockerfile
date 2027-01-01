# Dependency/build stage may access the network; never executes tests.
FROM rust:1.94.0-slim-bookworm AS source
RUN apt-get update && apt-get install -y --no-install-recommends python3 ca-certificates && rm -rf /var/lib/apt/lists/*
RUN rustup component add rustfmt clippy && rustup target add x86_64-apple-darwin aarch64-apple-darwin
WORKDIR /opt/unleech
COPY Cargo.toml Cargo.lock ./
RUN mkdir src && echo 'fn main() {}' > src/main.rs && cargo fetch --locked && rm -r src
COPY src src
COPY tests tests
COPY scripts scripts
FROM source AS build
RUN cargo build --locked --release


FROM source AS test
RUN touch /opt/unleech-test-sandbox
USER 10001:10001
ENV UNLEECH_TEST_SANDBOX=1 HOME=/tmp/home CARGO_TARGET_DIR=/tmp/target
ENTRYPOINT ["/opt/unleech/scripts/in-container.sh"]

FROM scratch AS artifact
COPY --from=build /opt/unleech/target/release/unleech /unleech
COPY README.md LICENSE /

FROM source AS formatter
RUN cargo fmt
FROM scratch AS formatted
COPY --from=formatter /opt/unleech/src /src
COPY --from=formatter /opt/unleech/tests /tests

FROM debian:bookworm-slim AS demo
RUN apt-get update && apt-get install -y --no-install-recommends python3 && rm -rf /var/lib/apt/lists/*
COPY --from=build /opt/unleech/target/release/unleech /usr/local/bin/
COPY scripts/demo.py /opt/demo.py
USER 10001:10001
ENV HOME=/tmp/guest
ENTRYPOINT ["python3","/opt/demo.py"]
