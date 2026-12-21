#!/usr/bin/env bash
# Run only in a disposable checkout: stage the launcher entry and native manifest.
set -euo pipefail
sdk=$1
export RUSTUP_TOOLCHAIN=1.99.1
version=$(python3 -c 'import tomllib;print(tomllib.load(open("horizon-mod.toml","rb"))["version"])')
grep -q "$SDK" horizon-mod.toml
sed -e '/^horizon-mod-api =/d' Cargo.toml > Cargo.tmp
printf '\n[lib]\ncrate-type = ["dylib"]\n' >> Cargo.tmp
mv Cargo.tmp Cargo.toml
sed -e 's|/\* MOD_ENTRIES \*/|"ysm_models" => crate::hooks,|' \
    -e "s|/\\* BUILT_MODS \\*/|mod_api::__private::native::BuiltMod { id: \"ysm_models\", version: \"$version\", side: mod_api::Side::Both },|" \
    -e "s|/\\* NATIVE_BUILD \\*/|$SDK ysm_models $version 1.99.1|" \
    "$sdk/native_mod_entry.rs.template" > src/__horizon_entry.rs
printf '\n#[allow(unsafe_code)] mod __horizon_entry;\n' >>src/lib.rs
export LD_LIBRARY_PATH="$sdk/deps:$(rustc --print target-libdir)"
export RUSTFLAGS="-C prefer-dynamic"
args=(-L "dependency=$sdk/deps" -L "dependency=$sdk/host" --extern "mod_api=$sdk/deps/libmod_api.so" --extern "mod_vocab=$sdk/deps/libmod_vocab.so" -C link-arg=-Wl,--disable-new-dtags -C 'link-arg=-Wl,-rpath,$ORIGIN')
cargo rustc --release --target "$TARGET" --lib -- "${args[@]}"
cargo rustc --profile test --message-format=json-render-diagnostics --target "$TARGET" --lib -- "${args[@]}" > test-build.jsonl
testbin=$(jq -er 'select(.reason=="compiler-artifact" and .profile.test and .executable!=null) | .executable' test-build.jsonl)
"$testbin"
mkdir dist
cp "target/$TARGET/release/libmod_ysm_models.so" dist/
(cd dist && sha256sum *.so >SHA256SUMS)
