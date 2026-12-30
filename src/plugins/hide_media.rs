//! Hide message media locally, with a bounded list stored separately for each account.
use super::{Plugin, enabled};
use crate::model::{Id, Message};
use std::collections::VecDeque;

const LIMIT: usize = 1000;

fn key(owner: Id) -> String { format!("hidden_{}", owner.0) }

fn load(owner: Id) -> VecDeque<Id> {
    let value = super::opt_raw(Plugin::HideMedia, &key(owner));
    value.as_ref().and_then(toml::Value::as_array).into_iter().flatten()
        .filter_map(|v| v.as_str()?.parse::<u64>().ok().map(Id)).take(LIMIT).collect()
}

fn with_ids<R>(ctx: &egui::Context, owner: Id, f: impl FnOnce(&mut VecDeque<Id>) -> R) -> R {
    ctx.data_mut(|data| f(data.get_temp_mut_or_insert_with(egui::Id::unique(("hide_media", owner)), || load(owner))))
}

pub fn hidden(ctx: &egui::Context, owner: Option<Id>, message: Id) -> bool {
    enabled(Plugin::HideMedia) && owner.is_some_and(|owner| with_ids(ctx, owner, |ids| ids.contains(&message)))
}

fn toggle_ids(ids: &mut VecDeque<Id>, message: Id) {
    if let Some(i) = ids.iter().position(|id| *id == message) {
        ids.remove(i);
    } else {
        while ids.len() >= LIMIT { ids.pop_front(); }
        ids.push_back(message);
    }
}

pub fn toggle(ctx: &egui::Context, owner: Id, message: Id) -> Result<(), String> {
    let value = with_ids(ctx, owner, |ids| {
        toggle_ids(ids, message);
        toml::Value::Array(ids.iter().map(|id| toml::Value::String(id.0.to_string())).collect())
    });
    super::set(Plugin::HideMedia, &key(owner), value)
}

pub fn has_media(message: &Message) -> bool {
    let own = |m: &Message| !m.attachments.is_empty() || !m.embeds.is_empty() || !m.sticker_items.is_empty() || crate::fake_nitro::single(&m.content).is_some();
    own(message) || message.message_snapshots.iter().any(|s| own(&s.message))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hiding_is_reversible_bounded_and_uses_account_keys() {
        let mut ids = VecDeque::new();
        for id in 0..=LIMIT { toggle_ids(&mut ids, Id(id as u64)); }
        assert_eq!(ids.len(), LIMIT);
        assert!(!ids.contains(&Id(0)));
        toggle_ids(&mut ids, Id(1));
        assert!(!ids.contains(&Id(1)));
        toggle_ids(&mut ids, Id(1));
        assert_eq!(ids.back(), Some(&Id(1)));
        assert_ne!(key(Id(1)), key(Id(2)));
    }
}
