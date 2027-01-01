//! What of moderation needs no network, no model and no key: rude words in a text, and whether a name may be taken.
//! Established libraries judge; this crate only asks them, and the app says what it refuses. See README.md.

use std::ops::RangeInclusive;

use precis_profiles::{UsernameCaseMapped, precis_core::profile::PrecisFastInvocation};
use rustrict::{Censor, Type};
use serde::{Deserialize, Serialize};
use unicode_security::{MixedScript, skeleton};

#[cfg(target_arch = "wasm32")]
mod wasm;

/// The libraries that judge, to be written down with a release: two programs judge alike only with the same ones. They are
/// pinned to these versions, for a new one may refuse a name somebody has had for years, or give it another skeleton.
pub const LIBRARIES: &str = "rustrict 0.7.42, precis-profiles 0.2.0, unicode-security 0.1.4";

/// The library's own categories of rude words. An app names those it refuses.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Rude {
    /// Slurs and abuse.
    Offensive,
    /// Words against somebody.
    Mean,
    /// Coarse words, also against nobody.
    Profane,
    /// Words of sex. Also the plain ones: "breast cancer" and "the victims of rape" are found too.
    Sexual,
}

/// The first of the categories in `refuse` that `text` holds.
///
/// A list knows words and not what is meant: a threat in clean words is not found, and who quotes an insult is taken for one
/// who insults. So nothing found says nothing, and for free text a hit is a hint. The numbers are in README.md.
pub fn rude(text: &str, refuse: &[Rude]) -> Option<Rude> {
    let found = Censor::from_str(text).analyze();
    refuse.iter().copied().find(|category| {
        let words = match category {
            Rude::Offensive => Type::OFFENSIVE,
            Rude::Mean => Type::MEAN,
            Rude::Profane => Type::PROFANE,
            Rude::Sexual => Type::SEXUAL,
        };
        // The library's own default also counts the mild ones, and there stand "gay", "Jews", "suicide" and "heroin".
        found.is(words & Type::MODERATE_OR_HIGHER)
    })
}

/// A name that may be taken.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Name {
    /// The one spelling to store and show (PRECIS `UsernameCaseMapped`, RFC 8265).
    pub normalized: String,
    /// Equal for two names that look alike (UTS #39). Keep this unique, not only the name.
    pub skeleton: String,
}

/// Why a name may not be taken.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum NameReason {
    /// Longer than any name; nothing else was looked at.
    TooLarge,
    /// Holds something no name may hold, such as a blank or an emoji; nothing else was looked at.
    Precis,
    /// Not as many characters as the app allows.
    Length,
    /// Letters of several scripts, which is how one name is made to look like another.
    MixedScript,
    /// Rude words of a category the app refuses.
    Profanity,
    /// Is a reserved name, or looks like one if the app asks for that.
    Reserved,
    /// An entry of the reserved list is no name. Refused, because the list would not protect what it is meant to.
    InvalidReserved,
}

/// What the app allows.
#[derive(Clone, Debug)]
pub struct NameRules<'a> {
    /// In characters of the stored spelling.
    pub length: RangeInclusive<usize>,
    /// Empty when a name that is already taken is only read again: what was accepted once stays somebody's name, whatever a
    /// newer list says.
    pub refuse: &'a [Rude],
    /// Names nobody may take.
    pub reserved: &'a [String],
    /// Refuse also what looks like a reserved name.
    pub look_alikes: bool,
}

/// Normalizing takes time with the length, so nobody may hand in a book.
const MAX_BYTES: usize = 4096;

/// The stored spelling of a name, or the reason why it has none.
fn normalize(raw: &str) -> Result<String, NameReason> {
    if raw.len() > MAX_BYTES {
        return Err(NameReason::TooLarge);
    }
    UsernameCaseMapped::enforce(raw)
        .map(|name| name.into_owned())
        .map_err(|_| NameReason::Precis)
}

/// May `raw` be taken as a name? All reasons against it, in the order of [`NameReason`].
///
/// Only one script at a time is allowed, which also refuses Japanese that mixes its scripts.
pub fn name(raw: &str, rules: &NameRules) -> Result<Name, Vec<NameReason>> {
    let normalized = normalize(raw).map_err(|reason| vec![reason])?;
    let key: String = skeleton(&normalized).collect();
    let scripts = normalized.as_str().resolve_script_set();
    let (mut reserved, mut invalid) = (false, false);
    for entry in rules.reserved {
        match normalize(entry) {
            Ok(entry) => {
                let looks_like = || rules.look_alikes && skeleton(&entry).eq(key.chars());
                reserved |= entry == normalized || looks_like();
            }
            Err(_) => invalid = true,
        }
    }
    let reasons: Vec<NameReason> = [
        (
            !rules.length.contains(&normalized.chars().count()),
            NameReason::Length,
        ),
        (
            !normalized.as_str().is_single_script() || scripts.base.is_empty(),
            NameReason::MixedScript,
        ),
        (
            rude(&normalized, rules.refuse).is_some(),
            NameReason::Profanity,
        ),
        (reserved, NameReason::Reserved),
        (invalid, NameReason::InvalidReserved),
    ]
    .into_iter()
    .filter_map(|(applies, reason)| applies.then_some(reason))
    .collect();
    if reasons.is_empty() {
        Ok(Name {
            normalized,
            skeleton: key,
        })
    } else {
        Err(reasons)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_libraries_named_are_the_ones_built_in() {
        for library in LIBRARIES.split(", ") {
            let (name, version) = library.split_once(' ').unwrap();
            let pin = format!("\"={version}\"");
            let pinned = include_str!("../Cargo.toml")
                .lines()
                .any(|line| line.starts_with(name) && line.contains(&pin));
            assert!(pinned, "{library}");
        }
    }

    #[test]
    fn a_category_is_found_only_when_it_is_asked_for() {
        use Rude::*;
        for (text, refuse, found) in [
            ("You stupid bitch", vec![Offensive], Some(Offensive)),
            ("Go kill yourself", vec![Mean, Offensive], Some(Mean)),
            ("You stupid bitch", vec![], None),
            ("This is shit", vec![Offensive, Mean], None),
            (
                "This is shit",
                vec![Offensive, Mean, Profane],
                Some(Profane),
            ),
            ("My breast cancer", vec![Offensive, Mean, Profane], None),
            ("My breast cancer", vec![Sexual], Some(Sexual)),
        ] {
            assert_eq!(rude(text, &refuse), found, "{text}");
        }
    }

    const AGAINST_SOMEBODY: &[Rude] = &[Rude::Offensive, Rude::Mean];

    #[test]
    fn insults_are_found_in_several_languages_and_in_disguise() {
        for text in [
            "Go kill yourself",
            "Ihr Hurensohn",
            "Hijo de puta",
            "\u{422}\u{44b} \u{441}\u{443}\u{43a}\u{430}",
            "f u c k you",
            "fu\u{441}k you",
        ] {
            assert!(rude(text, AGAINST_SOMEBODY).is_some(), "{text}");
        }
    }

    #[test]
    fn who_speaks_of_something_bad_does_not_insult() {
        for text in [
            "For gay people who cannot tell their parents.",
            "For Jews and Muslims, that they live in peace.",
            "For the victims of rape in the war.",
            "That I stop thinking about killing myself.",
            "That my son stops taking heroin.",
            "God, damn this war.",
            "F\u{fc}r die dicke Katze meiner Nachbarin.",
            "Por mi hijo negro, que nadie le haga da\u{f1}o.",
        ] {
            assert_eq!(rude(text, AGAINST_SOMEBODY), None, "{text}");
        }
    }

    fn check(
        raw: &str,
        refuse: &[Rude],
        reserved: &[&str],
        look_alikes: bool,
    ) -> Result<Name, Vec<NameReason>> {
        let reserved: Vec<String> = reserved.iter().map(|name| name.to_string()).collect();
        let rules = NameRules {
            length: 8..=32,
            refuse,
            reserved: &reserved,
            look_alikes,
        };
        name(raw, &rules)
    }

    #[test]
    fn a_good_name_gets_one_spelling_and_a_skeleton() {
        let taken = check("GardenClub", &[], &[], false).unwrap();
        assert_eq!(taken.normalized, "gardenclub");
        // A register keeps skeletons for years, so a change has to be noticed here.
        for (raw, key) in [
            ("GardenClub1", "gardenclubl"),
            ("summer0fun", "surnrnerOfun"),
        ] {
            assert_eq!(check(raw, &[], &[], false).unwrap().skeleton, key);
        }
    }

    #[test]
    fn every_reason_is_given_in_its_order() {
        use NameReason::*;
        let (long, all) = ("a".repeat(MAX_BYTES + 1), vec!["bitches", "no name"]);
        for (raw, reserved, reasons) in [
            (long.as_str(), vec![], vec![TooLarge]),
            ("two words", vec![], vec![Precis]),
            ("short", vec![], vec![Length]),
            ("p\u{430}ypalteam", vec![], vec![MixedScript]),
            ("gardenclub", vec![long.as_str()], vec![InvalidReserved]),
            (
                "bitches",
                all,
                vec![Length, Profanity, Reserved, InvalidReserved],
            ),
        ] {
            let found = check(raw, &[Rude::Offensive], &reserved, true);
            assert_eq!(found, Err(reasons), "{raw:.20}");
        }
    }

    #[test]
    fn the_app_says_whether_a_look_alike_of_a_reserved_name_is_refused() {
        for look_alikes in [false, true] {
            let refused = |raw| check(raw, &[], &["PayPalTeam"], look_alikes).is_err();
            assert!(refused("paypalteam"));
            assert_eq!(refused("paypa1team"), look_alikes);
        }
    }

    #[test]
    fn a_name_taken_long_ago_can_be_read_again() {
        let found = check("hurensohn88", &[Rude::Offensive], &[], true);
        assert_eq!(found, Err(vec![NameReason::Profanity]));
        assert!(check("hurensohn88", &[], &[], true).is_ok());
    }

    #[test]
    fn a_name_is_not_rude_because_of_whom_it_names() {
        for name in [
            "jewishcenter",
            "queerberlin",
            "lesbianclub",
            "breastcancer",
            "sexeducation",
            "scunthorpe",
        ] {
            let found = check(
                name,
                &[Rude::Offensive, Rude::Mean, Rude::Profane],
                &[],
                true,
            );
            assert!(found.is_ok(), "{name}");
        }
    }
}
