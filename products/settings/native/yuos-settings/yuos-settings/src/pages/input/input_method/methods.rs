// SPDX-License-Identifier: GPL-3.0-only

//! The input methods that Fcitx switches between. It keeps the list and stores it by itself.

use std::collections::BTreeMap;

const SERVICE: &str = "org.fcitx.Fcitx5";
const PATH: &str = "/controller";
const INTERFACE: &str = "org.fcitx.Fcitx.Controller1";

/// Come first among those of their language.
const COMMON: [&str; 4] = ["pinyin", "shuangpin", "wbx", "rime"];

#[derive(Clone, Debug, Default)]
pub struct Methods {
    group: String,
    layout: String,
    /// All that Fcitx has in its list, each with a keyboard layout of its own.
    items: Vec<(String, String)>,
    available: Vec<Method>,
}

#[derive(Clone, Debug)]
pub struct Method {
    pub id: String,
    pub title: String,
    language: Option<String>,
}

/// Keyboard layouts are in the same list; they belong to the Keyboard page.
fn is_method(id: &str) -> bool {
    !id.starts_with("keyboard-")
}

fn language(code: &str) -> Option<String> {
    match code.split('_').next()? {
        "zh" => Some(fl!("input-method", "chinese")),
        "ja" => Some(fl!("translate-language", "ja")),
        "ko" => Some(fl!("translate-language", "ko")),
        _ => None,
    }
}

async fn fcitx() -> zbus::Result<zbus::Proxy<'static>> {
    let bus = zbus::Connection::session().await?;
    zbus::Proxy::new(&bus, SERVICE, PATH, INTERFACE).await
}

impl Methods {
    pub async fn load() -> zbus::Result<Self> {
        type Known = (String, String, String, String, String, String, bool);

        let fcitx = fcitx().await?;
        let group: String = fcitx.call("CurrentInputMethodGroup", &()).await?;
        let (layout, items) = fcitx
            .call("InputMethodGroupInfo", &(group.as_str(),))
            .await?;
        let known: Vec<Known> = fcitx.call("AvailableInputMethods", &()).await?;

        let available: Vec<Method> = known
            .into_iter()
            .filter(|(id, ..)| is_method(id))
            .map(|(id, title, _, _, _, code, _)| Method {
                id,
                title,
                language: language(&code),
            })
            .collect();

        let mut methods = Self {
            group,
            layout,
            items,
            available,
        };
        // Nobody has to know what the only one for Japanese is called.
        let alone: Vec<(String, String)> = methods
            .by_language()
            .into_iter()
            .filter(|(_, own)| own.len() == 1)
            .map(|(language, own)| (own[0].id.clone(), language.to_owned()))
            .collect();
        for (id, language) in alone {
            if let Some(method) = methods.available.iter_mut().find(|own| own.id == id) {
                method.title = language;
            }
        }
        methods.available.sort_by_cached_key(|method| {
            let common = COMMON.iter().position(|id| *id == method.id);
            (common.unwrap_or(COMMON.len()), method.title.clone())
        });
        Ok(methods)
    }

    pub async fn save(self) -> zbus::Result<Self> {
        let list = (&self.group, &self.layout, &self.items);
        let () = fcitx()
            .await?
            .call("SetInputMethodGroupInfo", &list)
            .await?;
        Self::load().await
    }

    /// Those in use, in their order.
    pub fn used(&self) -> impl Iterator<Item = &Method> {
        self.items
            .iter()
            .filter_map(|(id, _)| self.available.iter().find(|method| method.id == *id))
    }

    pub fn uses(&self, id: &str) -> bool {
        self.items.iter().any(|(own, _)| own == id)
    }

    fn by_language(&self) -> BTreeMap<&str, Vec<&Method>> {
        let mut languages: BTreeMap<&str, Vec<&Method>> = BTreeMap::new();
        for method in &self.available {
            if let Some(language) = &method.language {
                languages.entry(language).or_default().push(method);
            }
        }
        languages
    }

    /// What there is to add: what stands for itself, then the languages with a choice.
    pub fn choices(&self) -> (Vec<&Method>, BTreeMap<&str, Vec<&Method>>) {
        let mut languages = self.by_language();
        languages.retain(|_, own| own.len() > 1);
        let single = |method: &&Method| {
            let language = method.language.as_deref();
            language.is_none_or(|language| !languages.contains_key(language))
        };
        (self.available.iter().filter(single).collect(), languages)
    }

    pub fn add(&mut self, id: String) {
        if !self.uses(&id) {
            self.items.push((id, String::new()));
        }
    }

    pub fn remove(&mut self, id: &str) {
        self.items.retain(|(own, _)| own != id);
    }

    /// Swaps one with the one before or after it.
    pub fn shift(&mut self, id: &str, by: isize) {
        let shown: Vec<usize> = (0..self.items.len())
            .filter(|at| is_method(&self.items[*at].0))
            .collect();
        if let Some(at) = shown.iter().position(|at| self.items[*at].0 == id)
            && let Some(other) = at.checked_add_signed(by).and_then(|to| shown.get(to))
        {
            self.items.swap(shown[at], *other);
        }
    }
}
