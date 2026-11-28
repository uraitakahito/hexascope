# usagescope の image。build の段で、画面（WebAssembly）と、それを埋め込んだ静的な binary を作り、動かす段は空の image に binary 1 つだけを置く。
# server は crates/server（package usagescope・binary usagescope-server）。image の中の path は /usagescope-server。
# data は持たない（volume も付けない）。
# build の段の Rust の版は rust-toolchain.toml と合わせる（合わないと、build の中で別の版を取りに行く）。
FROM docker.io/library/rust:1.100.0-alpine@sha256:8d0e82abfdf9a38071e07cabc5afba4ddbe077631a80e4e742a760c38beadc33 AS build
# bash と curl は ci/build-web.sh が使う（wasm-bindgen の CLI を取る）。tar・gzip・sha256sum・awk は、alpine に初めから在る物（busybox）で足りる。
RUN apk add --no-cache musl-dev bash curl
# 画面を WebAssembly にする時の target（rust-toolchain.toml にも書いてある）。この image の Rust は rustup で入れた物なので、
# rustup で足せる。cargo が初めて動く時に rustup が足すのを当てにせず、ここで名指して入れる。
RUN rustup target add wasm32-unknown-unknown
WORKDIR /src
COPY . .
# 画面（crates/app）を wasm にして、crates/server/web/ に置く。wasm-bindgen の CLI は、script の中の表の digest と
# 突き合わせて取る（alpine は musl なので、取るのは aarch64-unknown-linux-musl か x86_64-unknown-linux-musl の物）。
RUN ci/build-web.sh
# 上の画面を埋め込む（crates/server/build.rs）。画面が無いと代わりの物が埋め込まれるが、その image は
# ci/smoke-image.sh が通さない（/healthz の web が built であることを見る）。
RUN cargo build --release --locked -p usagescope

FROM scratch
COPY --from=build /src/target/release/usagescope-server /usagescope-server
# 聞く先（USAGESCOPE_CASTLIST_URL）は、動かす時に渡す（docs/src/run.md）。
ENV USAGESCOPE_LISTEN=0.0.0.0:8080
EXPOSE 8080
ENTRYPOINT ["/usagescope-server"]
