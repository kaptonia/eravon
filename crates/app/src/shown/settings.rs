use super::words::{id_kind_key, id_name, id_seat_key, id_seat_row_key, size_say};
use super::{width, Mark, Seen, Val};
use crate::lang::{fill1, fill2, t, Key};
use crate::roles::Role;
use crate::task::Kind;
use crate::trace::{self, Sink};
use crate::update::{shown, Phase};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum UpdatePress {
    Check,
    Fetch,
    Open,
    Cancel,
    AutoCheck(bool),
    AutoFetch(bool),
    Small(bool),
}

pub struct UpdateRow {
    pub lead: Option<Mark>,
    pub line: String,
    pub small: String,
    pub bar: Option<f32>,
    pub key: Option<(Key, UpdatePress, bool)>,
}

pub struct UpdateTurn {
    pub title: &'static str,
    pub sub: &'static str,
    pub on: bool,
    pub enabled: bool,
    pub press: UpdatePress,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Point {
    Step(crate::nav::Step),
    Backup,
}

pub fn service_label(base: &str) -> Key {
    use eravon_chain::rest::Service;
    match eravon_chain::rest::base_of(base).map(|t| Service::of(&t.host)) {
        Ok(Service::Etherscan) => Key::NetSvcEtherscan,
        Ok(Service::Blockscout) => Key::NetSvcBlockscout,
        _ => Key::NetSvcLike,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileBackup {
    There,
    NoPlace,
    Gone,
    Never,
}

pub fn file_backup(b: &crate::identity::BackupSeen) -> FileBackup {
    match (b.at == crate::identity::NO_BACKUP_AT, b.marked, b.exists && b.opens) {
        (false, _, true) => FileBackup::There,
        (false, _, false) => FileBackup::Gone,
        (true, true, _) => FileBackup::NoPlace,
        (true, false, _) => FileBackup::Never,
    }
}

pub struct Keys {
    pub name: String,
    pub sub: String,
    pub addr: Option<String>,
    pub addr_why: &'static str,
    pub unseated: bool,
    pub current: bool,
    pub has_words: bool,
    pub can_sign: bool,
    pub backed: (Mark, String),
    pub backup_at: (Mark, String),
    pub this_primary: bool,
    pub primary_name: String,
    pub count: usize,
    pub details: Vec<(&'static str, Val)>,
}

impl Keys {
    pub fn backed_fact(&self) -> (bool, &str) {
        if self.backup_at.0 == Mark::Bad {
            (false, &self.backup_at.1)
        } else {
            (self.backed.0 == Mark::Ok, &self.backed.1)
        }
    }
}

pub struct Data {
    pub measured: bool,
    pub content: String,
    pub usage: String,
    pub root: Option<String>,
    pub details: Vec<(&'static str, Val)>,
}

impl Seen<'_> {
    pub fn backup_point(&self) -> (Mark, String) {
        use crate::firstrun::Shade;
        let last = self.shell.machine.backup.as_ref();
        match (crate::firstrun::backup_point(last, self.shell.items_now, self.shell.machine.backup_failed), last) {
            (Shade::Red, _) => (Mark::Bad, t(Key::GapBackupFailed).to_string()),
            (Shade::Amber | Shade::Green, Some(b)) => (Mark::Ok, crate::when::when(b.at)),
            (Shade::Grey, Some(b)) => (Mark::Todo, crate::when::when(b.at)),
            _ => (Mark::Todo, t(Key::GapBackupNever).to_string()),
        }
    }

    pub fn checklist(&self) -> Vec<(Mark, &'static str, String)> {
        let key_mark = if self.shell.anchor.is_some() { Mark::Ok } else { Mark::Bad };
        let pin_mark = if self.shell.vault.absent() { Mark::Bad } else { Mark::Ok };
        let (backup, backup_say) = self.backup_point();
        vec![
            (key_mark, t(Key::PointAnchorKey), t(Key::GuideMakeKey).to_string()),
            (pin_mark, t(Key::IdPin), t(Key::GuideSetPin).to_string()),
            (backup, t(Key::WizBackupTitle), backup_say),
        ]
    }

    pub fn checks_go(&self) -> Vec<Point> {
        vec![Point::Step(crate::nav::Step::Key), Point::Step(crate::nav::Step::Pin), Point::Backup]
    }

    pub fn data_content(&self) -> String {
        match self.shell.backup_carries() {
            Some((ids, items, records)) => crate::lang::filln(Key::BackupContent, &[&ids.to_string(), &items.to_string(), &records.to_string()]),
            None => t(Key::SetNotRead).to_string(),
        }
    }

    pub fn data(&self) -> Data {
        let archive = self.shell.archive.as_ref();
        let content = self.data_content();
        let last = self.shell.machine.backup.as_ref();
        let root = self.shell.home.as_ref().map(|h| h.root().display().to_string());
        let lock = match self.shell.lock.as_ref() {
            None => t(Key::HomeNoLock).to_string(),
            Some(l) => format!("{} \u{b7} {}", l.mode().as_str(), l.holder()),
        };
        let miss = self.shell.home.as_ref().map(|h| h.missing()).unwrap_or_default();
        let details = vec![
            (t(Key::SetHomeOfSeat), root.clone().map(Val::mono).unwrap_or_else(|| Val::text(t(Key::HomeNotOpen)))),
            (t(Key::DataContent), Val::text(content.clone())),
            (t(Key::DataEncrypt), Val::figure(t(Key::DataEncryptHow).to_string())),
            (t(Key::DataBackupFile), last.map(|b| Val::mono(b.path.clone())).unwrap_or_else(|| Val::text(t(Key::SetNone)))),
            (t(Key::DataBackupHow), Val::figure(t(Key::DataBackupHowSay).to_string())),
            (t(Key::HomeWhere), Val::text(t(Key::HomeWhereNote))),
            (t(Key::HomeInstance), Val::mono(lock)),
            (t(Key::HomeMissingRooms), if miss.is_empty() { Val::text(t(Key::Nothing)) } else { Val::mono(miss.join(" ")) }),
        ];
        Data { measured: archive.is_some(), content, usage: archive.map(|a| size_say(a.bytes)).unwrap_or_else(|| t(Key::SetNotRead).to_string()), root, details }
    }

    pub fn keys(&self, more: Option<String>, key_rows: Vec<(&'static str, Val)>, own: Vec<(&'static str, Val)>, registry: String) -> Keys {
        let seat = self.shell.settings.role;
        let reg = self.shell.identities.as_ref();
        let current = reg.and_then(|r| r.now()).map(|(r, _)| r);
        let unseated = self.shell.seat_unseated();
        let has_words = current.is_some_and(|r| r.kind() == crate::identity::Kind::Words);
        let created = match current.map(|r| r.created.clone()) {
            Some(ref c) if c != crate::identity::NO_CREATED => c.get(0..10).unwrap_or(c).to_string(),
            _ => t(Key::IdCreatedNone).to_string(),
        };
        let addr = self.shell.anchor.filter(|_| !unseated).map(|a| a.hex());
        let seen = self.shell.backup_seen.as_ref();
        let file = seen.map(file_backup);
        let backed = match current {
            Some(r) => {
                let has_file = matches!(file, Some(FileBackup::There | FileBackup::NoPlace));
                let k = match (r.backed_words, has_file) {
                    (true, true) => Key::IdBackedBoth,
                    (true, false) => Key::IdBackedWords,
                    (false, true) => Key::IdBackedFile,
                    (false, false) => Key::IdNotBacked,
                };
                (if r.backed_words || has_file { Mark::Ok } else { Mark::Warn }, t(k).to_string())
            }
            None => (Mark::Todo, t(Key::SetNotRead).to_string()),
        };
        let backup_at = match file {
            Some(FileBackup::Never) => (Mark::Todo, t(Key::IdBackupNever).to_string()),
            Some(FileBackup::There) => (Mark::Ok, t(Key::IdBackupThere).to_string()),
            Some(FileBackup::NoPlace) => (Mark::Ok, t(Key::IdBackupNoPlace).to_string()),
            Some(FileBackup::Gone) => (Mark::Bad, t(Key::IdBackupGone).to_string()),
            None => (Mark::Todo, t(Key::SetNotRead).to_string()),
        };
        let primary = self.shell.primary.as_ref();
        let this_primary = match (primary, current) {
            (Some((p, _)), Some(r)) => p.eq_ignore_ascii_case(&r.id),
            _ => false,
        };
        let mut sub = match current {
            Some(_) if this_primary => format!("{} \u{b7} {}", t(id_seat_key(seat)), t(Key::IdPrimaryTag)),
            Some(r) => format!("{} \u{b7} {}", t(id_seat_key(seat)), t(id_kind_key(r.kind()))),
            None => String::new(),
        };
        if let Some(more) = current.and(more) {
            sub = if sub.is_empty() { more } else { format!("{sub} \u{b7} {more}") };
        }
        let mut raw: Vec<(&'static str, Val)> = Vec::new();
        if let Some(a) = &addr {
            raw.push((t(Key::IdAddress), Val::mono(a.clone())));
            raw.extend(key_rows);
        }
        for which in Role::ALL {
            raw.push((t(id_seat_row_key(which)), current.and_then(|r| r.current(which)).map(|a| Val::mono(a.hex())).unwrap_or_else(|| Val::text(t(Key::IdSeatEmpty)))));
        }
        if let Some(b) = seen.filter(|b| b.at != crate::identity::NO_BACKUP_AT) {
            raw.push((t(Key::IdBackupAt), Val::figure(b.at.clone())));
        }
        raw.push((t(Key::IdBackupAt), Val::text(backup_at.1.clone())));
        raw.push((t(Key::IdCreated), Val::figure(created)));
        raw.push((t(Key::IdStore), Val::text(t(Key::IdKeybox))));
        if has_words {
            raw.push((t(Key::IdPaths), Val::mono(Role::ALL.iter().map(|r| crate::family::path_text(*r)).collect::<Vec<_>>().join(" \u{b7} "))));
        }
        raw.push((t(Key::IdRegistry), Val::mono(registry)));
        raw.extend(own);
        Keys {
            name: current.map(id_name).unwrap_or_else(|| t(Key::IdNone).to_string()),
            sub,
            addr,
            addr_why: t(if unseated {
                Key::IdSeatEmpty
            } else if current.is_some() {
                Key::IdKeyMissing
            } else {
                Key::SetNoKey
            }),
            unseated,
            current: current.is_some(),
            has_words,
            can_sign: !unseated && self.shell.anchor.is_some(),
            backed,
            backup_at,
            this_primary,
            primary_name: primary.and_then(|(p, _)| reg.and_then(|r| r.find(p))).map(id_name).unwrap_or_else(|| t(Key::IdNone).to_string()),
            count: reg.map_or(0, |r| r.rows.len()),
            details: raw,
        }
    }

    pub fn zone_said(&self) -> String {
        if crate::when::zone() == crate::when::Zone::System && !crate::when::system_read() {
            t(Key::ZoneSystemUnread).to_string()
        } else {
            fill1(Key::ZoneExample, &crate::when::when(crate::when::wall_secs()))
        }
    }

    pub fn about_details(&self) -> Vec<(&'static str, Val)> {
        use super::fonts::{Place, Role as FontRole};
        let fonts: Vec<String> = FontRole::ALL
            .iter()
            .map(|role| match self.shell.fonts.face(*role) {
                Some(f) => {
                    let place = t(if f.place == Place::Embedded { Key::FontEmbedded } else { Key::FontFromSystem });
                    match f.licence() {
                        Some(l) => format!("{} {} \u{b7} {} \u{b7} {place} \u{b7} {l}", role.as_str(), f.file, f.index),
                        None => format!("{} {} \u{b7} {} \u{b7} {place}", role.as_str(), f.file, f.index),
                    }
                }
                None => format!("{} {}", role.as_str(), t(Key::Missing)),
            })
            .collect();
        let sink = match trace::sink() {
            Sink::Memory => t(Key::TraceMemory).to_string(),
            Sink::File(p) => width::file_name(&p.display().to_string()),
        };
        let flying = self.shell.tasks.flying();
        vec![
            (t(Key::BuildKind), Val::figure(crate::shell::build_kind().to_string())),
            (t(Key::FontGroup), Val::figure(fonts.join("\n"))),
            (t(Key::TraceSink), Val::mono(sink)),
            (t(Key::TaskInFlight), if flying.is_empty() { Val::text(t(Key::Nothing)) } else { Val::figure(flying.iter().map(|k| k.as_str()).collect::<Vec<_>>().join(" ")) }),
        ]
    }

    pub fn network_head(&self, up: impl Fn(u64) -> Option<bool>, chains: &[u64]) -> (String, Mark) {
        let online = crate::chainpages::Online::of(chains, up);
        match (online.chains, online.read, online.all()) {
            (0, _, _) => (t(Key::SetNetworkNone).to_string(), Mark::Warn),
            (1, 0, _) => (format!("{} \u{b7} {}", t(Key::ChainOne), t(Key::SetNotRead)), Mark::Todo),
            (n, 0, _) => (format!("{} \u{b7} {}", fill1(Key::ChainsCount, &n.to_string()), t(Key::SetNotRead)), Mark::Todo),
            (1, _, true) => (t(Key::ChainOneUp).to_string(), Mark::Ok),
            (1, _, false) => (t(Key::ChainOneDown).to_string(), Mark::Warn),
            (n, _, true) => (fill1(Key::ChainsOnlineAll, &n.to_string()), Mark::Ok),
            (n, _, false) => (fill2(Key::ChainsOnlineSome, &n.to_string(), &online.up.to_string()), Mark::Warn),
        }
    }

    pub fn update_row(&self) -> UpdateRow {
        use UpdatePress as P;
        let check = Some((Key::UpdateCheckGo, P::Check, false));
        let row = |lead, line: String, small: String, key| UpdateRow { lead, line, small, bar: None, key };
        match &self.shell.update.phase {
            Phase::Unknown => row(None, String::new(), String::new(), check),
            Phase::Current => row(Some(Mark::Ok), t(Key::UpdateCurrent).to_string(), String::new(), check),
            Phase::Unreached => row(Some(Mark::Warn), t(Key::UpdateUnreached).to_string(), String::new(), Some((Key::UpdateRetry, P::Check, false))),
            Phase::NoPackage(_) => row(Some(Mark::Warn), t(Key::UpdateNoPackage).to_string(), String::new(), check),
            Phase::Found(r) => row(None, fill1(Key::UpdateFound, &shown(r.version)), fill2(Key::UpdateFoundSmall, &r.published, &size_say(r.package.size)), Some((Key::UpdateFetchGo, P::Fetch, true))),
            Phase::Fetching(r) => {
                let stage = crate::task::stage(Kind::UpdateFetch).unwrap_or_default();
                if stage.at == crate::update::VERIFYING {
                    return row(Some(Mark::Busy), fill1(Key::UpdateVerifying, &shown(r.version)), String::new(), None);
                }
                let total = if stage.total > 0 { u64::from(stage.total) << 10 } else { r.package.size };
                let done = u64::from(stage.done) << 10;
                UpdateRow {
                    lead: None,
                    line: fill1(Key::UpdateFetching, &shown(r.version)),
                    small: format!("{} / {}", size_say(done), size_say(total)),
                    bar: Some(if total > 0 { done as f32 / total as f32 } else { 0.0 }),
                    key: Some((Key::CfBack, P::Cancel, false)),
                }
            }
            Phase::Ready(r) => row(Some(Mark::Ok), fill1(Key::UpdateReady, &shown(r.version)), fill1(Key::UpdateReadySmall, &r.block.to_string()), Some((Key::UpdateInstall, P::Open, true))),
            Phase::Summed(r) => row(Some(Mark::Ok), fill1(Key::UpdateSummed, &shown(r.version)), t(Key::UpdateSummedSmall).to_string(), Some((Key::UpdateInstall, P::Open, true))),
            Phase::Failed { release, sums } => row(
                Some(Mark::Bad),
                fill1(if *sums { Key::UpdateSumsFailed } else { Key::UpdateChainFailed }, &shown(release.version)),
                t(Key::UpdateDeletedSmall).to_string(),
                Some((Key::UpdateRefetch, P::Fetch, false)),
            ),
            Phase::Unverified(r) => row(Some(Mark::Warn), fill1(Key::UpdateUnverified, &shown(r.version)), t(Key::UpdateNoMainnet).to_string(), Some((Key::UpdateRetry, P::Fetch, false))),
        }
    }

    pub fn update_turns(&self) -> [UpdateTurn; 3] {
        use UpdatePress as P;
        let unlocked = self.shell.unlocked();
        let m = &self.shell.machine;
        let (check_on, fetch_on, small_on) = (m.update_check, m.update_fetch, m.takes_small());
        [
            UpdateTurn { title: t(Key::UpdateAutoCheck), sub: "", on: check_on, enabled: unlocked, press: P::AutoCheck(!check_on) },
            UpdateTurn { title: t(Key::UpdateAutoFetch), sub: t(Key::UpdateAutoFetchSub), on: check_on && fetch_on, enabled: unlocked && check_on, press: P::AutoFetch(!fetch_on) },
            UpdateTurn { title: t(Key::UpdateSmall), sub: t(Key::UpdateSmallSub), on: small_on, enabled: unlocked, press: P::Small(!small_on) },
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_files_backup_is_judged_once() {
        use crate::identity::{BackupSeen, NO_BACKUP_AT};
        let seen = |at: &str, marked: bool, there: bool| BackupSeen { at: at.to_string(), marked, exists: there, opens: there };
        assert_eq!(file_backup(&seen(NO_BACKUP_AT, true, false)), FileBackup::NoPlace, "imported from a key file");
        assert_eq!(file_backup(&seen(NO_BACKUP_AT, false, false)), FileBackup::Never);
        assert_eq!(file_backup(&seen("/k/key.json", true, true)), FileBackup::There);
        assert_eq!(file_backup(&seen("/k/key.json", true, false)), FileBackup::Gone);
        assert_eq!(file_backup(&BackupSeen { at: "/k/key.json".into(), marked: true, exists: true, opens: false }), FileBackup::Gone, "there but not opening as this key");
    }
}
