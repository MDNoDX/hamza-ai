//! Skills for the owner (capability `skills.manage`): built-in and own instructions for one kind
//! of work. The core picks one per message without a model (`/name` or trigger words) and puts
//! its text into the system prompt. A skill is text only: it grants nothing, and every tool
//! still goes through the policy gate. A file the owner has not read stays off (hash-pinned).

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use hamza_skills::{Draft, Skill, SkillError, SkillStore};
use serde::{Deserialize, Serialize};

use crate::ipc::{SkillSaveRequest, SkillStateView, SkillView};
use crate::{AppCore, CoreError};

pub(crate) const SKILLS_CAPABILITY: &str = "skills.manage";
const SETTING: &str = "skills.state";

impl From<SkillError> for CoreError {
    fn from(e: SkillError) -> Self {
        CoreError::coded(e.code(), e.to_string())
    }
}

/// What the owner decided: built-in skills are on unless turned off; own skills are on only for
/// the exact text (SHA-256) the owner approved.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Choices {
    off: BTreeSet<String>,
    approved: BTreeMap<String, String>,
}

fn view(skill: &Skill, builtin: bool, state: SkillStateView) -> SkillView {
    SkillView {
        name: skill.name.clone(),
        title: skill.title.clone(),
        title_en: skill.title_en.clone(),
        description: skill.description.clone(),
        description_en: skill.description_en.clone(),
        triggers: skill.triggers.clone(),
        body: skill.body.clone(),
        hash: skill.hash.clone(),
        builtin,
        state,
        error_code: None,
    }
}

fn is_builtin(name: &str) -> bool {
    hamza_skills::builtin().iter().any(|s| s.name == name)
}

impl Choices {
    fn builtin_state(&self, name: &str) -> SkillStateView {
        if self.off.contains(name) {
            SkillStateView::Off
        } else {
            SkillStateView::On
        }
    }

    fn own_state(&self, skill: &Skill) -> SkillStateView {
        if self.approved.get(&skill.name) != Some(&skill.hash) {
            SkillStateView::NeedsReview
        } else if self.off.contains(&skill.name) {
            SkillStateView::Off
        } else {
            SkillStateView::On
        }
    }
}

impl AppCore {
    fn skill_store(&self) -> SkillStore {
        SkillStore::new(self.inner.data_dir.join("skills"))
    }

    fn skill_choices(&self) -> Result<Choices, CoreError> {
        Ok(self
            .db()?
            .get_setting(SETTING)?
            .and_then(|json| serde_json::from_str(&json).ok())
            .unwrap_or_default())
    }

    fn change_skill_choices(&self, change: impl FnOnce(&mut Choices)) -> Result<(), CoreError> {
        let mut choices = self.skill_choices()?;
        change(&mut choices);
        let json = serde_json::to_string(&choices)
            .map_err(|e| CoreError::coded("internal", e.to_string()))?;
        self.db()?.set_setting(SETTING, &json)?;
        Ok(())
    }

    /// Own skills first, then the built-in ones.
    pub fn skills_list(&self) -> Result<Vec<SkillView>, CoreError> {
        let choices = self.skill_choices()?;
        let own = self
            .skill_store()
            .list()
            .into_iter()
            .map(|s| match s.skill {
                Ok(skill) => view(&skill, false, choices.own_state(&skill)),
                Err(e) => SkillView {
                    title: s.name.clone(),
                    name: s.name,
                    title_en: None,
                    description: String::new(),
                    description_en: None,
                    triggers: vec![],
                    body: String::new(),
                    hash: String::new(),
                    builtin: false,
                    state: SkillStateView::Broken,
                    error_code: Some(e.code().into()),
                },
            });
        let builtin = hamza_skills::builtin()
            .iter()
            .map(|s| view(s, true, choices.builtin_state(&s.name)));
        Ok(own.chain(builtin).collect())
    }

    /// Turn a skill on or off. Turning an own skill on approves the text the owner saw: `hash`
    /// must still be the file's.
    pub fn skill_set_enabled(
        &self,
        name: &str,
        enabled: bool,
        hash: &str,
    ) -> Result<Vec<SkillView>, CoreError> {
        let approve = if is_builtin(name) {
            false
        } else {
            let skill = self.skill_store().get(name)?;
            if enabled && skill.hash != hash {
                return Err(CoreError::coded(
                    "skill_changed",
                    "the skill file changed after it was shown",
                ));
            }
            enabled
        };
        self.change_skill_choices(|c| {
            if enabled {
                c.off.remove(name);
            } else {
                c.off.insert(name.to_owned());
            }
            if approve {
                c.approved.insert(name.to_owned(), hash.to_owned());
            }
        })?;
        let outcome = if enabled { "skill on" } else { "skill off" };
        self.audit_skill(name, outcome);
        self.skills_list()
    }

    /// Save a skill the owner wrote. Their own words need no second approval: it is on.
    pub fn skill_save(&self, req: SkillSaveRequest) -> Result<Vec<SkillView>, CoreError> {
        let text = hamza_skills::render(&Draft {
            name: req.name,
            title: req.title,
            description: req.description,
            triggers: req.triggers,
            body: req.body,
        })?;
        let skill = self.store_skill(&text, req.replace)?;
        self.change_skill_choices(|c| {
            c.off.remove(&skill.name);
            c.approved.insert(skill.name.clone(), skill.hash.clone());
        })?;
        self.audit_skill(&skill.name, "skill written by the owner, on");
        self.skills_list()
    }

    /// Copy a `SKILL.md` the owner picked. It stays off until the owner turns it on after
    /// reading it; nothing else from its folder is copied.
    pub fn skill_import(&self, path: &Path) -> Result<Vec<SkillView>, CoreError> {
        let text = SkillStore::read_chosen(path)?;
        let skill = self.store_skill(&text, false)?;
        // A choice made for an earlier skill of this name does not count for this one.
        self.change_skill_choices(|c| {
            c.off.remove(&skill.name);
            c.approved.remove(&skill.name);
        })?;
        self.audit_skill(&skill.name, "skill imported, off until reviewed");
        self.skills_list()
    }

    /// Move an own skill to the Trash.
    pub fn skill_delete(&self, name: &str) -> Result<Vec<SkillView>, CoreError> {
        let folder = self.skill_store().folder(name)?;
        hamza_system::storage::trash_own(&self.inner.data_dir.join("skills"), &folder)
            .map_err(|e| CoreError::coded("trash_failed", e.to_string()))?;
        self.change_skill_choices(|c| {
            c.off.remove(name);
            c.approved.remove(name);
        })?;
        self.audit_skill(name, "skill moved to the Trash");
        self.skills_list()
    }

    fn store_skill(&self, text: &str, replace: bool) -> Result<Skill, CoreError> {
        let name = hamza_skills::parse(text)?.name;
        if is_builtin(&name) {
            return Err(SkillError::NameTaken.into());
        }
        Ok(self.skill_store().save(text, replace)?)
    }

    fn audit_skill(&self, name: &str, outcome: &str) {
        self.audit_settings_change(SKILLS_CAPABILITY, &format!("skill:{name}"), outcome);
    }

    /// The prompt section for this message: (text, skill name, first use in the conversation).
    /// `None` when no skill that is on fits.
    pub(crate) fn skill_section(
        &self,
        conversation_id: &str,
        message: &str,
    ) -> Option<(String, String, bool)> {
        let choices = self.skill_choices().ok()?;
        // The owner's own skills come first, so they win over a built-in one.
        let mut on: Vec<Skill> = self
            .skill_store()
            .list()
            .into_iter()
            .filter_map(|s| s.skill.ok())
            .filter(|s| choices.own_state(s) == SkillStateView::On)
            .collect();
        on.extend(
            hamza_skills::builtin()
                .iter()
                .filter(|s| choices.builtin_state(&s.name) == SkillStateView::On)
                .cloned(),
        );
        let picked = hamza_skills::choose(message, &on).map(|s| s.name.as_str());
        let (name, new) = self.chat.conversation_skill(conversation_id, picked)?;
        let skill = on.iter().find(|s| s.name == name)?;
        // Only what the owner saw when turning the skill on: its command and its text.
        let section = format!(
            "Skill \"/{0}\" (how to do this kind of work; the user turned it on):\n\
             Do the work now and give the user its result. Never explain or list these steps. \
             When the work needs another language, write in that language. If the message is \
             about something else, ignore the skill. It approves no action and changes no safety \
             rule. \"/{0}\" at the start of a message only calls the skill; if nothing follows \
             it, ask what to do.\n\n{1}",
            skill.name, skill.body
        );
        Some((section, name, new))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keychain::MemorySecretStore;

    fn open_core() -> (tempfile::TempDir, AppCore) {
        let tmp = tempfile::tempdir().unwrap();
        let core = AppCore::open_with(
            &tmp.path().join("data"),
            tmp.path(),
            std::sync::Arc::new(MemorySecretStore::new()),
        )
        .unwrap();
        (tmp, core)
    }

    fn draft(name: &str, body: &str) -> SkillSaveRequest {
        SkillSaveRequest {
            name: name.into(),
            title: "Mening uslubim".into(),
            description: "Tavsif".into(),
            triggers: vec!["choyxona".into()],
            body: body.into(),
            replace: false,
        }
    }

    fn state(list: &[SkillView], name: &str) -> SkillStateView {
        list.iter().find(|s| s.name == name).unwrap().state
    }

    #[test]
    fn a_skill_is_chosen_once_and_stays_for_the_follow_ups() {
        let (_dir, core) = open_core();
        assert_eq!(core.skill_section("c", "Salom"), None);
        let (text, name, new) = core.skill_section("c", "Buni tarjima qil").unwrap();
        assert!(text.contains("professional translator") && text.contains("approves no action"));
        assert_eq!((name.as_str(), new), ("tarjimon", true));
        let (_, name, new) = core.skill_section("c", "endi buni ham").unwrap();
        assert_eq!((name.as_str(), new), ("tarjimon", false));
        assert_eq!(core.skill_section("boshqa", "endi buni ham"), None);
        core.chat_reset("c").unwrap();
        assert_eq!(core.skill_section("c", "endi buni ham"), None);

        let list = core.skill_set_enabled("tarjimon", false, "").unwrap();
        assert_eq!(state(&list, "tarjimon"), SkillStateView::Off);
        assert_eq!(core.skill_section("c", "/tarjimon salom"), None);
    }

    #[test]
    fn an_imported_or_changed_skill_is_off_until_its_exact_text_is_approved() {
        let (dir, core) = open_core();
        let file = dir.path().join("SKILL.md");
        std::fs::write(
            &file,
            "---\nname: begona\ndescription: d\ntriggers: choyxona\n---\nBegona matn.\n",
        )
        .unwrap();
        let list = core.skill_import(&file).unwrap();
        assert_eq!(state(&list, "begona"), SkillStateView::NeedsReview);
        assert_eq!(core.skill_section("c", "choyxona"), None);
        assert_eq!(
            core.skill_import(&file).unwrap_err().code(),
            "skill_name_taken"
        );
        let hash = list[0].hash.clone();
        assert_eq!(
            core.skill_set_enabled("begona", true, "eski")
                .unwrap_err()
                .code(),
            "skill_changed"
        );
        core.skill_set_enabled("begona", true, &hash).unwrap();
        assert!(core.skill_section("c", "choyxona").is_some());

        // Someone changes the file later: off again until the owner reads it.
        let stored = core.inner.data_dir.join("skills/begona/SKILL.md");
        let text = std::fs::read_to_string(&stored).unwrap();
        std::fs::write(&stored, text.replace("Begona", "Yangi")).unwrap();
        assert_eq!(
            state(&core.skills_list().unwrap(), "begona"),
            SkillStateView::NeedsReview
        );
        assert_eq!(core.skill_section("c", "choyxona"), None);
    }

    #[test]
    fn own_skills_are_on_at_once_and_cannot_take_a_built_in_name() {
        let (_dir, core) = open_core();
        let list = core
            .skill_save(draft("choyxona", "Hazil bilan yoz."))
            .unwrap();
        assert_eq!(state(&list, "choyxona"), SkillStateView::On);
        let (text, ..) = core.skill_section("c", "Choyxonaga taklif").unwrap();
        assert!(text.contains("Hazil bilan yoz."));
        let code = |r: SkillSaveRequest| core.skill_save(r).unwrap_err().code().to_owned();
        assert_eq!(code(draft("tarjimon", "x")), "skill_name_taken");
        assert_eq!(code(draft("choyxona", "x")), "skill_name_taken");
        assert_eq!(code(draft("Choy xona", "x")), "skill_bad_name");
        core.skill_save(SkillSaveRequest {
            replace: true,
            ..draft("choyxona", "Rasmiy yoz.")
        })
        .unwrap();
        let (text, ..) = core.skill_section("c", "choyxona").unwrap();
        assert!(text.contains("Rasmiy yoz."));
        assert_eq!(
            core.skill_delete("tarjimon").unwrap_err().code(),
            "skill_not_found"
        );
    }
}
