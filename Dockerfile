# Kreative Kompanion server + web app in one small image.

FROM node:26-alpine AS web
WORKDIR /src/web
COPY web/package.json web/package-lock.json ./
RUN npm ci
COPY LICENSE /src/LICENSE
COPY web/ ./
RUN npm run typecheck && npm run build

FROM rust:1-alpine AS server
RUN apk add --no-cache musl-dev
# sqlite-vec's C source uses the BSD names u_int8_t/u_int16_t/u_int64_t, which musl lacks
# (CI builds on glibc and never sees it). Map them to the standard types.
ENV CFLAGS="-Du_int8_t=uint8_t -Du_int16_t=uint16_t -Du_int64_t=uint64_t"
WORKDIR /src/server
COPY machine-stats/ /src/machine-stats/
COPY server/ ./
RUN cargo build --release --locked

# The runner for each PC (static Linux binary and Windows .exe), served from /dist by the
# one-line installer and the runners' self-update, so a fresh install needs no host build.
FROM rust:1-alpine AS runner
RUN apk add --no-cache musl-dev mingw-w64-gcc && rustup target add x86_64-pc-windows-gnu
COPY machine-stats/ /src/machine-stats/
COPY runner/ /src/runner/
WORKDIR /src/runner
RUN set -eu; \
    version=$(awk -F'"' '/^version = /{print $2; exit}' Cargo.toml); \
    mkdir /dist; \
    if [ "$(uname -m)" = "x86_64" ]; then \
        cargo build --release --locked; \
        cp target/release/kompanion-runner "/dist/kompanion-runner-$version-x86_64-linux-musl"; \
    fi; \
    cargo build --release --locked --target x86_64-pc-windows-gnu; \
    cp target/x86_64-pc-windows-gnu/release/kompanion-runner.exe "/dist/kompanion-runner-$version-x86_64-windows-gnu.exe"; \
    rm -rf target
WORKDIR /dist
RUN for f in kompanion-runner-*; do sha256sum "$f" > "$f.sha256"; done

FROM alpine:3
# ffmpeg (LGPL/GPL): asset previews (images and audio), run at nice 19.
RUN apk add --no-cache ca-certificates ffmpeg poppler-utils && adduser -D -H -u 10001 kompanion && mkdir /data && chown kompanion /data
COPY --from=server /src/server/target/release/kompanion-server /usr/local/bin/kompanion-server
COPY --from=web /src/web/dist /app/web
# The role skills, shown read-only on the Capabilities page.
COPY skills/ /app/skills/
# Saved ComfyUI workflows (M6-05).
COPY studio/ /app/studio/
COPY --from=runner /dist /dist
USER kompanion
ENV KOMPANION_CONFIG=/config/kompanion.toml
VOLUME /data
EXPOSE 8080
# Busybox wget; the check assumes the default bind (0.0.0.0:8080).
HEALTHCHECK --interval=30s --timeout=5s --start-period=30s CMD ["wget", "-q", "-O", "/dev/null", "http://127.0.0.1:8080/api/status"]
ENTRYPOINT ["/usr/local/bin/kompanion-server"]
