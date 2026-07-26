FROM rust:1-bookworm AS builder
WORKDIR /workspace
COPY . .
RUN cargo build --locked --release -p vision-service --features franken-ocr

FROM debian:bookworm-slim
RUN useradd --system --create-home --home-dir /nonexistent --shell /usr/sbin/nologin edufusion \
    && mkdir -p /etc/edufusion /tmp/edufusion/vision-service /models/ocr \
    && chown -R edufusion:edufusion /tmp/edufusion
COPY --from=builder /workspace/target/release/vision-service /usr/local/bin/vision-service
COPY services/vision-service/config/vision-service.example.toml /etc/edufusion/vision-service.toml
USER edufusion
EXPOSE 3000
ENTRYPOINT ["vision-service"]
CMD ["--config", "/etc/edufusion/vision-service.toml"]
