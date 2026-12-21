use std::{env, fs, path::PathBuf};
fn main() {
    let mut source = String::new();
    for (name, dir, ext) in [
        ("ytree", "ytrees", "ytree"),
        ("yanim", "yanims", "yanim"),
        ("baked", "baked_models", "bin"),
    ] {
        source.push_str(&format!(
            "pub(crate) fn {name}(slug:&str)->Option<&'static [u8]>{{match slug {{\n"
        ));
        println!("cargo:rerun-if-changed={dir}");
        for slug in [
            "chatgpt_dragon",
            "chatgpt_kaltsit",
            "claude_butterfly",
            "claude_ojousama",
            "deepseek_chan",
            "deepseek_whale",
            "gemini_cheshire",
            "gemini_nekomiya",
            "lyco_ip",
            "yuqian",
            "m_2d4d7e3b824960ae",
        ] {
            let path = PathBuf::from(dir).join(format!("{slug}.{ext}"));
            if path.is_file() {
                source.push_str(&format!(
                    "{slug:?}=>Some(include_bytes!({:?})),\n",
                    path.canonicalize().unwrap()
                ));
            }
        }
        source.push_str("_=>None,}}\n");
    }
    fs::write(
        PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("assets.rs"),
        source,
    )
    .unwrap();
}
