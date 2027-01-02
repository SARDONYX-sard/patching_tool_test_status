use behavior_patch::actors;

use super::mod_file::ActorDef;

pub fn actors(name: Option<&str>) -> Result<(), String> {
    if let Some(name) = name {
        let actor = actors::ALL.into_iter().find(|actor| actor.name == name);
        let actor = ActorDef::from(actor.ok_or_else(|| format!("no actor `{name}`: see `patch_gen actors`"))?);
        println!("{}", serde_json::to_string_pretty(&actor).map_err(|error| error.to_string())?);
        return Ok(());
    }
    println!("{:<24} {:<8} {:<6} folder", "name", "nemesis", "pairs");
    for actor in actors::ALL {
        let yes = |yes| if yes { "yes" } else { "-" };
        let (nemesis, pairs) = (yes(actor.nemesis_knows_characters), yes(actor.pairs.is_some()));
        println!("{:<24} {nemesis:<8} {pairs:<6} {}", actor.name, actor.folder);
    }
    println!(
        "\nnemesis: the formats `nemesis` and `pandora_nemesis` can add animations to it\n\
         pairs:   `paired` and `kill_move` work in the formats of Nemesis"
    );
    Ok(())
}
