// Baked player models shipped inside the mod: Android has no desktop `player_models`
// folder, and the game's working directory is not the game folder there.
pub(crate) fn ytree(slug: &str) -> Option<&'static [u8]> {
    Some(match slug {
        "chatgpt_dragon" => include_bytes!("../ytrees/chatgpt_dragon.ytree"),
        "chatgpt_kaltsit" => include_bytes!("../ytrees/chatgpt_kaltsit.ytree"),
        "claude_butterfly" => include_bytes!("../ytrees/claude_butterfly.ytree"),
        "claude_ojousama" => include_bytes!("../ytrees/claude_ojousama.ytree"),
        "deepseek_chan" => include_bytes!("../ytrees/deepseek_chan.ytree"),
        "deepseek_whale" => include_bytes!("../ytrees/deepseek_whale.ytree"),
        "gemini_cheshire" => include_bytes!("../ytrees/gemini_cheshire.ytree"),
        "gemini_nekomiya" => include_bytes!("../ytrees/gemini_nekomiya.ytree"),
        "lyco_ip" => include_bytes!("../ytrees/lyco_ip.ytree"),
        "yuqian" => include_bytes!("../ytrees/yuqian.ytree"),
        _ => return None,
    })
}

pub(crate) fn yanim(slug: &str) -> Option<&'static [u8]> {
    Some(match slug {
        "chatgpt_dragon" => include_bytes!("../yanims/chatgpt_dragon.yanim"),
        "chatgpt_kaltsit" => include_bytes!("../yanims/chatgpt_kaltsit.yanim"),
        "claude_butterfly" => include_bytes!("../yanims/claude_butterfly.yanim"),
        "claude_ojousama" => include_bytes!("../yanims/claude_ojousama.yanim"),
        "deepseek_chan" => include_bytes!("../yanims/deepseek_chan.yanim"),
        "deepseek_whale" => include_bytes!("../yanims/deepseek_whale.yanim"),
        "gemini_cheshire" => include_bytes!("../yanims/gemini_cheshire.yanim"),
        "gemini_nekomiya" => include_bytes!("../yanims/gemini_nekomiya.yanim"),
        "lyco_ip" => include_bytes!("../yanims/lyco_ip.yanim"),
        "yuqian" => include_bytes!("../yanims/yuqian.yanim"),
        _ => return None,
    })
}

pub(crate) fn baked(slug: &str) -> Option<&'static [u8]> {
    Some(match slug {
        "chatgpt_dragon" => include_bytes!("../baked_models/chatgpt_dragon.bin"),
        "chatgpt_kaltsit" => include_bytes!("../baked_models/chatgpt_kaltsit.bin"),
        "claude_butterfly" => include_bytes!("../baked_models/claude_butterfly.bin"),
        "claude_ojousama" => include_bytes!("../baked_models/claude_ojousama.bin"),
        "deepseek_chan" => include_bytes!("../baked_models/deepseek_chan.bin"),
        "deepseek_whale" => include_bytes!("../baked_models/deepseek_whale.bin"),
        "gemini_cheshire" => include_bytes!("../baked_models/gemini_cheshire.bin"),
        "gemini_nekomiya" => include_bytes!("../baked_models/gemini_nekomiya.bin"),
        "lyco_ip" => include_bytes!("../baked_models/lyco_ip.bin"),
        "m_2d4d7e3b824960ae" => include_bytes!("../baked_models/m_2d4d7e3b824960ae.bin"),
        "yuqian" => include_bytes!("../baked_models/yuqian.bin"),
        _ => return None,
    })
}