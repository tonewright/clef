// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::sync::OnceLock;

use serde::de::DeserializeOwned;
use serde::Serialize;
use xxmi_logic::{limited, STEPS};
use xxmi_world::Asking;

use crate::{asks, Answer, Ask, Mod, Question, Refused, World};

/// The number of the rules an answer is read by. It moves with the answer a case expects, or how one is spelled, and only
/// with them; an answer kept under another is never found.
pub const READING: u32 = 1;

/// Where a host keeps answers. A name is digits and letters and says all its bytes rest on, so what lies under one is
/// never wrong, only gone: a host may lose or throw away any at any time, and throws away by age, as a name is not looked
/// for again once an ini, a reply or [`READING`] moved.
pub trait Store: Sync {
    /// The bytes last written under `name`.
    fn read(&self, name: &str) -> Option<Vec<u8>>;

    /// Keeps `bytes` under `name`, in the place of any there.
    fn write(&self, name: &str, bytes: &[u8]);
}

// Asked under many worlds a mod's answers may rest on as many lists of questions, and a lookup asks each in turn.
const LISTS: usize = 32;

impl Mod {
    /// As [`Mod::ask`], where `store` holds the answer from an earlier ask of the same inis, the same ask and a world that
    /// replies the same to every question it rests on; else it is worked out and kept there. The answer is the same
    /// either way.
    ///
    /// # Errors
    ///
    /// As [`Mod::ask`]. A refusal is not kept.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::collections::BTreeMap;
    /// use std::sync::Mutex;
    /// use clef::{Ini, Mod, Silent, Store, Whole};
    ///
    /// #[derive(Default)]
    /// struct Held(Mutex<BTreeMap<String, Vec<u8>>>);
    /// impl Store for Held {
    ///     fn read(&self, name: &str) -> Option<Vec<u8>> {
    ///         self.0.lock().unwrap().get(name).cloned()
    ///     }
    ///     fn write(&self, name: &str, bytes: &[u8]) {
    ///         self.0.lock().unwrap().insert(name.into(), bytes.into());
    ///     }
    /// }
    ///
    /// let ini = "[TextureOverrideComponent0]\nhash = 0a0b0c0d\nmatch_first_index = 0\nmatch_index_count = 900\ndrawindexed = 900, 0, 0\n";
    /// let open = || Mod::open(&xxmi_frameworks::WWMI, vec![Ini::own(r"Mods\A\mod.ini", ini)]);
    /// let (store, whole) = (Held::default(), Whole { inis: &[r"Mods\A\mod.ini"] });
    /// let first = open()?.ask_kept(&whole, &Silent, &store)?;
    /// assert_eq!(open()?.ask_kept(&whole, &Silent, &store)?, first);
    /// # Ok::<(), clef::Refused>(())
    /// ```
    pub fn ask_kept<A>(&self, ask: &A, world: &dyn World, store: &dyn Store) -> Result<Answer<A::Said>, Refused>
    where
        A: Ask<Said: Send + Serialize + DeserializeOwned> + Sync,
    {
        let name = self.name_of(ask);
        let asking = Asking::new(world);
        let looked = side_by_side::deep(|| limited(STEPS, || looked_up(&name, &asking, store)));
        let mut lists = match looked {
            Some(Ok(answer)) => return Ok(answer),
            Some(Err(lists)) => lists,
            None => Vec::new(),
        };
        let trial = asking.trial();
        let said = self.said(ask, &trial)?;
        let answer = Answer { said, asked: trial.asked() };
        store.write(&under(&name, &answer.asked), &sealed(&answer.said));
        let list: Vec<Question> = answer.asked.keys().cloned().collect();
        if !lists.contains(&list) {
            lists.drain(..(lists.len() + 1).saturating_sub(LISTS));
            lists.push(list);
            store.write(&name, &sealed(&lists));
        }
        Ok(answer)
    }

    fn name_of(&self, ask: &impl asks::Sealed) -> String {
        let read = self.digest.get_or_init(|| {
            let inis: Vec<(&str, &str, u8)> = self.gathered.inis().iter().map(|ini| (ini.path.as_str(), ini.text.as_str(), ini.whose as u8)).collect();
            digest(&(READING, self.gathered.framework().spelled(), inis))
        });
        format!("{:032x}", digest(&(read.to_le_bytes(), ask.spelled())))
    }
}

/// The digest of what a mod is read from, worked out once.
pub(crate) type Digest = OnceLock<u128>;

// The answer kept, else the lists of questions it may rest on.
fn looked_up<T: DeserializeOwned>(name: &str, asking: &Asking<'_>, store: &dyn Store) -> Result<Answer<T>, Vec<Vec<Question>>> {
    let lists: Vec<Vec<Question>> = store.read(name).and_then(|bytes| opened(&bytes)).unwrap_or_default();
    for list in &lists {
        let trial = asking.trial();
        list.iter().for_each(|question| _ = trial.reply(question.clone()));
        let asked = trial.asked();
        if let Some(said) = store.read(&under(name, &asked)).and_then(|bytes| opened(&bytes)) {
            return Ok(Answer { said, asked });
        }
        asking.keep(asked);
    }
    Err(lists)
}

fn under(name: &str, asked: &crate::Asked) -> String {
    format!("{name}{:032x}", digest(asked))
}

fn digest(of: &(impl Serialize + ?Sized)) -> u128 {
    fnv_hash::wide(&packed::pack(of).expect("its lists know their lengths"))
}

// The digest goes before what it is of, so a file cut short or spoiled on a disk is no answer.
fn sealed(data: &(impl Serialize + ?Sized)) -> Vec<u8> {
    let bytes = packed::pack(data).expect("its lists know their lengths");
    [&fnv_hash::wide(&bytes).to_le_bytes(), &bytes[..]].concat()
}

fn opened<T: DeserializeOwned>(bytes: &[u8]) -> Option<T> {
    let (seal, bytes) = bytes.split_first_chunk::<16>()?;
    (fnv_hash::wide(bytes).to_le_bytes() == *seal).then(|| packed::unpack(bytes).ok()).flatten()
}
