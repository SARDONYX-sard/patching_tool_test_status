//! The actors of the game: where their behaviors are, and which objects of them get what a mod adds.
//!
//! Only numbers and names, read from the files of the game. An actor that is not here can be described in the same way.

/// The files of a kind of actor, and the objects of its graph.
#[derive(Debug, PartialEq, Eq)]
pub struct ActorFiles {
    /// e.g. `character`, `troll`. Also the name in FNIS lists of creatures: `FNIS_<mod>_troll_List.txt`.
    pub name: &'static str,
    /// e.g. `actors/troll`, in `meshes`.
    pub folder: &'static str,
    /// In `folder`.
    pub skeleton: &'static str,
    /// The behavior with the root of the graph, in `folder`. Its file name is the name of its folder in a Nemesis
    /// patch, and that of Pandora's patch.
    pub master: &'static str,
    /// The state machine that the new states go into: that which FNIS adds its behaviors to.
    pub root_state_machine: &'static str,
    /// Character files, in `folder`. Each has `animationNames`, and the game wants an animation in all of them.
    pub characters: &'static [&'static str],
    /// Nemesis knows the character files by name (`defaultmale`). Of most creatures it knows none: their
    /// animations cannot be registered by a Nemesis patch.
    pub nemesis_knows_characters: bool,
    /// The projects in `animationdatasinglefile.txt`, e.g. `DefaultMale~1`.
    pub anim_data: &'static [&'static str],
    /// The event that ends an idle, back to the default state.
    pub return_event: &'static str,
    /// The default state of [`Self::root_state_machine`], if [`Self::return_event`] works only inside of it (its
    /// transition is no global wildcard). Then a new state needs a transition to it: without, the actor stays in the
    /// state at the end of the clip, and cannot play it again. As a mod sees it: it works once.
    pub return_state: Option<i32>,
    /// Where animations of two actors go. None: not known, a [`crate::Pair`] with it is an error.
    pub pairs: Option<PairPlace>,
}

/// The state machines that have the animations of two actors of the game, as FNIS and d-merge use them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PairPlace {
    pub paired: &'static str,
    pub kill_moves: &'static str,
    /// The set of `animationsetdatasinglefile.txt` that a creature always has. None: a set for each event, as humans
    /// have them.
    pub set: Option<&'static str>,
}

impl ActorFiles {
    #[must_use]
    pub fn is_character(&self) -> bool {
        self.name == "character"
    }

    /// A file of [`Self::folder`], e.g. [`Self::skeleton`], as [`crate::GameFiles`] reads it.
    #[must_use]
    pub fn path(&self, file: &str) -> String {
        format!("meshes/{}/{file}", self.folder)
    }

    /// `FNIS_<namespace>_List.txt`, or `FNIS_<namespace>_<creature>_List.txt`.
    #[must_use]
    pub fn fnis_list_name(&self, namespace: &str) -> String {
        match self.name {
            "character" => format!("FNIS_{namespace}_List.txt"),
            creature => format!("FNIS_{namespace}_{creature}_List.txt"),
        }
    }

    /// The behavior that FNIS for modders writes, in `folder`.
    #[must_use]
    pub fn fnis_behavior_path(&self, namespace: &str) -> String {
        // In the folder of the master: `behaviors wolf/` for the wolf.
        let folder = self.master.rsplit_once('/').map_or("behaviors", |(folder, _)| folder);
        match self.name {
            "character" => format!("{folder}/FNIS_{namespace}_Behavior.hkx"),
            creature => format!("{folder}/FNIS_{namespace}_{creature}_Behavior.hkx"),
        }
    }
}

/// All actors that are described here.
pub static ALL: [&ActorFiles; 22] = [
    &CHARACTER,
    &TROLL,
    &BEAR,
    &WOLF,
    &SABRECAT,
    &SPRIGGAN,
    &GIANT,
    &FALMER,
    &DEER,
    &CHICKEN,
    &SKEEVER,
    &HAGRAVEN,
    &FROSTBITE_SPIDER,
    &STEAM_CENTURION,
    &GARGOYLE,
    &CHAURUS_FLYER,
    &RIEKLING,
    &BOAR,
    &SCRIB,
    &LURKER,
    &BALLISTA,
    &DRAUGR,
];

pub static CHARACTER: ActorFiles = ActorFiles {
    name: "character",
    folder: "actors/character",
    skeleton: "character assets/skeleton.hkx",
    master: "behaviors/0_master.hkx",
    root_state_machine: "#0340",
    characters: &["characters/defaultmale.hkx", "characters female/defaultfemale.hkx"],
    nemesis_knows_characters: true,
    anim_data: &["DefaultMale~1", "DefaultFemale~1"],
    return_event: "IdleForceDefaultState",
    return_state: None,
    pairs: Some(PairPlace { paired: "#0724", kill_moves: "#0788", set: None }),
};

pub static TROLL: ActorFiles = ActorFiles {
    name: "troll",
    folder: "actors/troll",
    skeleton: "character assets/skeleton.hkx",
    master: "behaviors/trollbehavior.hkx",
    root_state_machine: "#0724",
    characters: &["characters/troll.hkx"],
    nemesis_knows_characters: false,
    anim_data: &["TrollProject~1"],
    return_event: "returnToDefault",
    return_state: Some(0),
    pairs: None,
};

pub static BEAR: ActorFiles = ActorFiles {
    name: "bear",
    folder: "actors/bear",
    skeleton: "character assets/skeleton.hkx",
    master: "behaviors/bearbehavior.hkx",
    root_state_machine: "#0151",
    characters: &["characters/bearcharacter.hkx"],
    nemesis_knows_characters: false,
    anim_data: &["BearProject~1"],
    return_event: "returnToDefault",
    return_state: None,
    pairs: None,
};

pub static WOLF: ActorFiles = ActorFiles {
    name: "wolf",
    folder: "actors/canine",
    skeleton: "character assets wolf/skeleton.hkx",
    master: "behaviors wolf/wolfbehavior.hkx",
    root_state_machine: "#0169",
    characters: &["characters wolf/wolf.hkx"],
    nemesis_knows_characters: false,
    anim_data: &["WolfProject~1"],
    return_event: "returnToDefault",
    return_state: None,
    pairs: None,
};

pub static SABRECAT: ActorFiles = ActorFiles {
    name: "sabrecat",
    folder: "actors/sabrecat",
    skeleton: "character assets/skeleton.hkx",
    master: "behaviors/sabrecatbehavior.hkx",
    root_state_machine: "#0140",
    characters: &["characters/sabrecat.hkx"],
    nemesis_knows_characters: false,
    anim_data: &["SabreCatProject~1"],
    return_event: "returnToDefault",
    return_state: None,
    pairs: None,
};

pub static SPRIGGAN: ActorFiles = ActorFiles {
    name: "spriggan",
    folder: "actors/spriggan",
    skeleton: "character assets/skeleton.hkx",
    master: "behaviors/sprigganbehavior.hkx",
    root_state_machine: "#0635",
    characters: &["characters/spriggan.hkx"],
    nemesis_knows_characters: false,
    anim_data: &["Spriggan~1"],
    return_event: "returnToDefault",
    return_state: Some(1),
    pairs: None,
};

pub static GIANT: ActorFiles = ActorFiles {
    name: "giant",
    folder: "actors/giant",
    skeleton: "character assets/skeleton.hkx",
    master: "behaviors/giantbehavior.hkx",
    root_state_machine: "#0822",
    characters: &["characters/giantcharacter.hkx"],
    nemesis_knows_characters: false,
    anim_data: &["GiantProject~1"],
    return_event: "returnToDefault",
    return_state: None,
    pairs: None,
};

pub static FALMER: ActorFiles = ActorFiles {
    name: "falmer",
    folder: "actors/falmer",
    skeleton: "character assets/skeleton.hkx",
    master: "behaviors/falmerbehavior.hkx",
    root_state_machine: "#1314",
    characters: &["characters/falmer.hkx"],
    nemesis_knows_characters: false,
    anim_data: &["FalmerProject~1"],
    return_event: "returnToDefault",
    return_state: None,
    pairs: None,
};

pub static DEER: ActorFiles = ActorFiles {
    name: "deer",
    folder: "actors/deer",
    skeleton: "character assets/skeleton.hkx",
    master: "behaviors/deerbehavior.hkx",
    root_state_machine: "#0145",
    characters: &["characters/deercharater.hkx"],
    nemesis_knows_characters: false,
    anim_data: &["DeerProject~1"],
    return_event: "returnToDefault",
    return_state: None,
    pairs: None,
};

pub static CHICKEN: ActorFiles = ActorFiles {
    name: "chicken",
    folder: "actors/ambient/chicken",
    skeleton: "character assets/skeleton.hkx",
    master: "behaviors/chickenbehavior.hkx",
    root_state_machine: "#0332",
    characters: &["characters/chickencharater.hkx"],
    nemesis_knows_characters: false,
    anim_data: &["ChickenProject~1"],
    return_event: "ReturnDefaultState",
    return_state: None,
    pairs: None,
};

pub static SKEEVER: ActorFiles = ActorFiles {
    name: "skeever",
    folder: "actors/skeever",
    skeleton: "character assets/skeleton.hkx",
    master: "behaviors/skeeverbehavior.hkx",
    root_state_machine: "#0132",
    characters: &["characters/skeevercharacter.hkx"],
    nemesis_knows_characters: false,
    anim_data: &["SkeeverProject~1"],
    return_event: "returnToDefault",
    return_state: None,
    pairs: None,
};

pub static HAGRAVEN: ActorFiles = ActorFiles {
    name: "hagraven",
    folder: "actors/hagraven",
    skeleton: "character assets/skeleton.hkx",
    master: "behaviors/havgravenbehavior.hkx",
    root_state_machine: "#0634",
    characters: &["characters/hagravencharacter.hkx"],
    nemesis_knows_characters: false,
    anim_data: &["HagravenProject~1"],
    return_event: "returnToDefault",
    return_state: None,
    pairs: None,
};

pub static FROSTBITE_SPIDER: ActorFiles = ActorFiles {
    name: "frostbitespider",
    folder: "actors/frostbitespider",
    skeleton: "character assets/skeleton.hkx",
    master: "behaviors/frostbitespiderbehavior.hkx",
    root_state_machine: "#0412",
    characters: &["characters/frostbitespidercharacter.hkx"],
    nemesis_knows_characters: false,
    anim_data: &["FrostbiteSpiderProject~1"],
    return_event: "ReturnToDefault",
    return_state: Some(0),
    pairs: None,
};

pub static STEAM_CENTURION: ActorFiles = ActorFiles {
    name: "dwarvensteamcenturion",
    folder: "actors/dwarvensteamcenturion",
    skeleton: "character assets/skeleton.hkx",
    master: "behaviors/steambehavior.hkx",
    root_state_machine: "#0552",
    characters: &["characters/dwarvensteam.hkx"],
    nemesis_knows_characters: false,
    anim_data: &["SteamProject~1"],
    return_event: "forceFurnExit",
    return_state: Some(0),
    pairs: None,
};

pub static GARGOYLE: ActorFiles = ActorFiles {
    name: "vampirebrute",
    folder: "actors/dlc01/vampirebrute",
    skeleton: "character assets/skeleton.hkx",
    master: "behaviors/vampirebrutebehavior.hkx",
    root_state_machine: "#0527",
    characters: &["characters/vampirebrutecharacter.hkx"],
    nemesis_knows_characters: false,
    anim_data: &["VampireBruteProject~1"],
    return_event: "returnToDefault",
    return_state: Some(2),
    pairs: None,
};

pub static CHAURUS_FLYER: ActorFiles = ActorFiles {
    name: "chaurusflyer",
    folder: "actors/dlc01/chaurusflyer",
    skeleton: "character assets/skeleton.hkx",
    master: "behaviors/chaurusflyerbehavior.hkx",
    root_state_machine: "#0406",
    characters: &["characters/chaurusflyercharacter.hkx"],
    nemesis_knows_characters: false,
    anim_data: &["ChaurusFlyer~1"],
    return_event: "returnToDefault",
    return_state: None,
    pairs: None,
};

pub static RIEKLING: ActorFiles = ActorFiles {
    name: "riekling",
    folder: "actors/dlc02/riekling",
    skeleton: "character assets/skeleton.hkx",
    master: "behaviors/rieklingbehavior.hkx",
    root_state_machine: "#0769",
    characters: &["characters/rieklingcharacter.hkx"],
    nemesis_knows_characters: false,
    anim_data: &["RieklingProject~1"],
    return_event: "returnToDefault",
    return_state: None,
    pairs: None,
};

pub static BOAR: ActorFiles = ActorFiles {
    name: "boarriekling",
    folder: "actors/dlc02/boarriekling",
    skeleton: "character assets/skeleton.hkx",
    master: "behaviors/boarbehavior.hkx",
    root_state_machine: "#0584",
    characters: &["characters/boar.hkx"],
    nemesis_knows_characters: false,
    anim_data: &["BoarProject~1"],
    return_event: "returnToDefault",
    return_state: None,
    pairs: None,
};

pub static SCRIB: ActorFiles = ActorFiles {
    name: "scrib",
    folder: "actors/dlc02/scrib",
    skeleton: "character assets/skeleton.hkx",
    master: "behaviors/scribbehavior.hkx",
    root_state_machine: "#0605",
    characters: &["characters/scrib.hkx"],
    nemesis_knows_characters: false,
    anim_data: &["ScribProject~1"],
    return_event: "returnToDefault",
    return_state: None,
    pairs: None,
};

pub static LURKER: ActorFiles = ActorFiles {
    name: "benthiclurker",
    folder: "actors/dlc02/benthiclurker",
    skeleton: "character assets/skeleton.hkx",
    master: "behaviors/benthiclurkerbehavior.hkx",
    root_state_machine: "#0733",
    characters: &["characters/benthiclurkercharacter.hkx"],
    nemesis_knows_characters: false,
    anim_data: &["BenthicLurkerProject~1"],
    return_event: "returnToDefault",
    return_state: None,
    pairs: None,
};

pub static BALLISTA: ActorFiles = ActorFiles {
    name: "dwarvenballistacenturion",
    folder: "actors/dlc02/dwarvenballistacenturion",
    skeleton: "character assets/skeleton.hkx",
    master: "behaviors/bcbehavior.hkx",
    root_state_machine: "#0492",
    characters: &["characters/ballistacenturion.hkx"],
    nemesis_knows_characters: false,
    anim_data: &["BallistaCenturion~1"],
    return_event: "forceFurnExit",
    return_state: Some(0),
    pairs: None,
};

/// Nemesis knows both its character files.
pub static DRAUGR: ActorFiles = ActorFiles {
    name: "draugr",
    folder: "actors/draugr",
    skeleton: "character assets/skeleton.hkx",
    master: "behaviors/draugrbehavior.hkx",
    root_state_machine: "#2026",
    characters: &["characters/draugr.hkx", "characterskeleton/draugr_skeleton.hkx"],
    nemesis_knows_characters: true,
    anim_data: &["DraugrProject~1", "DraugrSkeletonProject~1"],
    return_event: "forceFurnExit",
    return_state: None,
    pairs: Some(PairPlace { paired: "#0346", kill_moves: "#0346", set: Some("Draugr_MTSolo") }),
};
