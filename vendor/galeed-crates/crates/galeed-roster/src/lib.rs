#![forbid(unsafe_code)]
#![cfg_attr(any(feature = "ablate-k4-decode", feature = "ablate-k4-tables"), allow(dead_code, unused_imports))]

pub mod answer;
pub mod harness;

use galeed::cryptox;
use galeed::hexform;
use galeed::json::{self, Value};
use std::collections::BTreeMap;

pub const KIND_ROSTER: &str = "galeed.roster/1";
pub const KIND_GUILDCARD: &str = "galeed.guildcard/1";
pub const KIND_JUDGE: &str = "galeed.judge/1";
pub const KIND_GUILDAMANAH: &str = "galeed.guildamanah/1";
pub const POINTER_PREFIX: &str = "galeed:guild:";
pub const ZERO: &str = "0x0000000000000000000000000000000000000000";
pub const LAST_POSITION: (u64, u64) = (json::INT_MAX, json::INT_MAX);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Roster,
    Guildcard,
    Judge,
    Guildamanah,
    Verifier,
}

impl Kind {
    pub const ALL: [Kind; 5] = [Kind::Roster, Kind::Guildcard, Kind::Judge, Kind::Guildamanah, Kind::Verifier];

    pub const fn prefix(self) -> &'static str {
        match self {
            Kind::Roster => "galeed.roster/",
            Kind::Guildcard => "galeed.guildcard/",
            Kind::Judge => "galeed.judge/",
            Kind::Guildamanah => "galeed.guildamanah/",
            Kind::Verifier => "galeed.verifier/",
        }
    }

    pub const fn word(self) -> &'static str {
        match self {
            Kind::Roster => "roster",
            Kind::Guildcard => "guildcard",
            Kind::Judge => "judge",
            Kind::Guildamanah => "guildamanah",
            Kind::Verifier => "verifier",
        }
    }

    pub fn of_word(w: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|k| k.word() == w)
    }
}

pub mod key {
    pub const KIND: &str = "kind";
    pub const GUILD: &str = "guild";
    pub const CHAIN_ID: &str = "chainId";
    pub const ISSUED: &str = "issued";
    pub const NAME: &str = "name";
    pub const JUDGES: &str = "judges";
    pub const BENCH: &str = "bench";
    pub const VERIFIERS: &str = "verifiers";
    pub const PROTOCOLS: &str = "protocols";
    pub const ADDR: &str = "addr";
    pub const VERSION: &str = "version";
    pub const SHA256: &str = "sha256";
    pub const QUOTES: &str = "quotes";
    pub const TO: &str = "to";
    pub const HOLDER: &str = "holder";
    pub const JUDGE: &str = "judge";
    pub const AMANAH: &str = "amanah";
    pub const ENTRY_ID: &str = "entry_id";
    pub const LEDGER: &str = "ledger";
    pub const ROOT: &str = "root";
    pub const BASIS: &str = "basis";
    pub const HOME: &str = "home";
    pub const NOTE_MD: &str = "note_md";
    pub const TEXT_MD: &str = "text_md";
    pub const VENUES: &str = "venues";
    pub const CONTRACT: &str = "contract";
    pub const CODE_HASH: &str = "codeHash";
}

pub const ROSTER_TABLE: [&str; 6] = [key::KIND, key::GUILD, key::CHAIN_ID, key::ISSUED, key::JUDGES, key::BENCH];
const GUILDCARD_TABLE: [&str; 6] = [key::KIND, key::GUILD, key::ISSUED, key::NAME, key::HOME, key::NOTE_MD];
const JUDGE_TABLE: [&str; 8] = [key::KIND, key::JUDGE, key::ISSUED, key::AMANAH, key::LEDGER, key::NAME, key::HOME, key::NOTE_MD];
const GUILDAMANAH_TABLE: [&str; 8] = [key::KIND, key::GUILD, key::CHAIN_ID, key::ISSUED, key::VERSION, key::TEXT_MD, key::VENUES, key::QUOTES];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Publication {
    pub emitter: String,
    pub block_number: u64,
    pub log_index: u64,
    pub document: Vec<u8>,
    pub word: String,
}

impl Publication {
    pub fn of(emitter: &str, block_number: u64, log_index: u64, document: &[u8]) -> Publication {
        Publication { emitter: emitter.to_string(), block_number, log_index, document: document.to_vec(), word: hexform::encode(&cryptox::keccak256(document)) }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Status {
    pub emitter: String,
    pub block_number: u64,
    pub log_index: u64,
    pub active: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Declaration {
    pub emitter: String,
    pub block_number: u64,
    pub log_index: u64,
    pub to: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Accession {
    pub emitter: String,
    pub block_number: u64,
    pub log_index: u64,
    pub holder: String,
    pub root: String,
}

#[derive(Clone, Debug, Default)]
pub struct Logs {
    pub publications: Vec<Publication>,
    pub statuses: Vec<Status>,
    pub declarations: Vec<Declaration>,
    pub accessions: Vec<Accession>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecodeError {
    Hash,
    Json,
    Kind,
    RosterGuild,
    RosterChain,
    RosterIssued,
    RosterJudges,
    RosterBench,
    JudgeJudge,
    JudgeIssued,
    JudgeAmanah,
    JudgeLedger,
    JudgeName,
    JudgeHome,
    JudgeNote,
    GuildamanahGuild,
    GuildamanahChain,
    GuildamanahIssued,
    GuildamanahVersion,
    GuildamanahText,
    GuildamanahVenues,
    GuildamanahQuotes,
    GuildcardGuild,
    GuildcardIssued,
    GuildcardName,
    GuildcardHome,
    GuildcardNote,
}

impl DecodeError {
    pub const fn name(self) -> &'static str {
        match self {
            DecodeError::Hash => "E_HASH",
            DecodeError::Json => "E_JSON",
            DecodeError::Kind => "E_KIND",
            DecodeError::RosterGuild => "E_ROSTER_GUILD",
            DecodeError::RosterChain => "E_ROSTER_CHAIN",
            DecodeError::RosterIssued => "E_ROSTER_ISSUED",
            DecodeError::RosterJudges => "E_ROSTER_JUDGES",
            DecodeError::RosterBench => "E_ROSTER_BENCH",
            DecodeError::JudgeJudge => "E_JUDGE_JUDGE",
            DecodeError::JudgeIssued => "E_JUDGE_ISSUED",
            DecodeError::JudgeAmanah => "E_JUDGE_AMANAH",
            DecodeError::JudgeLedger => "E_JUDGE_LEDGER",
            DecodeError::JudgeName => "E_JUDGE_NAME",
            DecodeError::JudgeHome => "E_JUDGE_HOME",
            DecodeError::JudgeNote => "E_JUDGE_NOTE",
            DecodeError::GuildamanahGuild => "E_GUILDAMANAH_GUILD",
            DecodeError::GuildamanahChain => "E_GUILDAMANAH_CHAIN",
            DecodeError::GuildamanahIssued => "E_GUILDAMANAH_ISSUED",
            DecodeError::GuildamanahVersion => "E_GUILDAMANAH_VERSION",
            DecodeError::GuildamanahText => "E_GUILDAMANAH_TEXT",
            DecodeError::GuildamanahVenues => "E_GUILDAMANAH_VENUES",
            DecodeError::GuildamanahQuotes => "E_GUILDAMANAH_QUOTES",
            DecodeError::GuildcardGuild => "E_GUILDCARD_GUILD",
            DecodeError::GuildcardIssued => "E_GUILDCARD_ISSUED",
            DecodeError::GuildcardName => "E_GUILDCARD_NAME",
            DecodeError::GuildcardHome => "E_GUILDCARD_HOME",
            DecodeError::GuildcardNote => "E_GUILDCARD_NOTE",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Roster {
    pub guild: String,
    pub chain_id: u64,
    pub issued: u64,
    pub judges: Vec<String>,
    pub bench: Option<Value>,
    pub unknown_fields: Vec<String>,
    pub raw: Value,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuildCard {
    pub guild: String,
    pub issued: u64,
    pub name: Option<String>,
    pub home: Option<String>,
    pub note_md: Option<String>,
    pub unknown_fields: Vec<String>,
    pub raw: Value,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JudgeDoc {
    pub judge: String,
    pub issued: u64,
    pub entry_id: String,
    pub root: String,
    pub basis: Value,
    pub name: Option<String>,
    pub home: Option<String>,
    pub note_md: Option<String>,
    pub unknown_fields: Vec<String>,
    pub raw: Value,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Venue {
    pub chain_id: u64,
    pub contract: String,
    pub code_hash: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Covenant {
    pub guild: String,
    pub chain_id: u64,
    pub issued: u64,
    pub version: u64,
    pub text_md: String,
    pub sha256: String,
    pub venues: Option<Vec<Venue>>,
    pub quotes: Option<Value>,
    pub unknown_fields: Vec<String>,
    pub raw: Value,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Doc {
    Roster(Roster),
    GuildCard(GuildCard),
    Judge(JudgeDoc),
    Covenant(Covenant),
    Unknown(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bench {
    pub verifiers: Vec<Verifier>,
    pub protocols: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Verifier {
    pub addr: String,
    pub named: Option<(String, Vec<String>)>,
}

fn str_of<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    v.get(k).and_then(Value::as_str)
}

fn hex20_of(v: &Value, k: &str) -> Option<String> {
    str_of(v, k).filter(|s| hexform::is_hex20(s)).map(str::to_string)
}

fn hex32_of(v: &Value, k: &str) -> Option<String> {
    str_of(v, k).filter(|s| hexform::is_hex32(s)).map(str::to_string)
}

fn hex32_list(v: Option<&Value>) -> Option<Vec<String>> {
    match v? {
        Value::Arr(a) => a.iter().map(|x| x.as_str().filter(|s| hexform::is_hex32(s)).map(str::to_string)).collect(),
        _ => None,
    }
}

fn int_member(v: &Value, k: &str) -> Option<u64> {
    match v.get(k) {
        Some(Value::Int(n)) => Some(*n),
        _ => None,
    }
}

fn optional<T>(v: &Value, k: &str, form: impl Fn(&Value) -> Option<T>, fault: DecodeError) -> Result<Option<T>, DecodeError> {
    match v.get(k) {
        None => Ok(None),
        Some(x) => form(x).map(Some).ok_or(fault),
    }
}

fn string_form(x: &Value) -> Option<String> {
    x.as_str().map(str::to_string)
}

pub fn int_spelling(s: &str) -> Option<u64> {
    if !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    match json::read_open(s.as_bytes()) {
        Some(Value::Int(n)) => Some(n),
        _ => None,
    }
}

fn element_address(e: &Value) -> Option<String> {
    match e {
        Value::Str(s) if hexform::is_hex20(s) => Some(s.clone()),
        Value::Obj(_) => hex20_of(e, key::ADDR),
        _ => None,
    }
}

fn verifier_form(e: &Value) -> Option<Verifier> {
    match e {
        Value::Str(s) if hexform::is_hex20(s) => Some(Verifier { addr: s.clone(), named: None }),
        Value::Obj(_) => {
            let addr = hex20_of(e, key::ADDR)?;
            let name = str_of(e, key::NAME)?.to_string();
            let protocols = hex32_list(e.get(key::PROTOCOLS))?;
            Some(Verifier { addr, named: Some((name, protocols)) })
        }
        _ => None,
    }
}

pub fn bench_form(v: &Value) -> Option<Bench> {
    v.as_obj()?;
    let verifiers = match v.get(key::VERIFIERS)? {
        Value::Arr(a) => a.iter().map(verifier_form).collect::<Option<Vec<_>>>()?,
        _ => return None,
    };
    let protocols = hex32_list(v.get(key::PROTOCOLS))?;
    Some(Bench { verifiers, protocols })
}

pub fn basis_form(basis: &Value) -> bool {
    let input = Value::Obj(vec![
        ("anchors".to_string(), Value::Arr(Vec::new())),
        (key::BASIS.to_string(), basis.clone()),
        (key::ROOT.to_string(), Value::Str(hexform::encode(&[0u8; 20]))),
    ]);
    galeed::audit::read_input(&input).is_some()
}

fn venues_form(v: &Value) -> Option<Vec<Venue>> {
    match v {
        Value::Arr(a) => a
            .iter()
            .map(|e| {
                e.as_obj()?;
                Some(Venue { chain_id: int_member(e, key::CHAIN_ID)?, contract: hex20_of(e, key::CONTRACT)?, code_hash: hex32_of(e, key::CODE_HASH)? })
            })
            .collect(),
        _ => None,
    }
}

fn unknown_fields(v: &Value, table: &[&str]) -> Vec<String> {
    let mut out: Vec<String> = v.as_obj().unwrap_or_default().iter().map(|(k, _)| k.clone()).filter(|k| !table.contains(&k.as_str())).collect();
    out.sort_by(|a, b| a.as_bytes().cmp(b.as_bytes()));
    out
}

fn readable(p: &Publication) -> Result<Value, DecodeError> {
    if hexform::encode(&cryptox::keccak256(&p.document)) != p.word {
        return Err(DecodeError::Hash);
    }
    json::read_open(&p.document).filter(|v| v.as_obj().is_some()).ok_or(DecodeError::Json)
}

#[cfg(feature = "ablate-k4-decode")]
fn readable_unhashed(p: &Publication) -> Result<Value, DecodeError> {
    json::read_open(&p.document).filter(|v| v.as_obj().is_some()).ok_or(DecodeError::Json)
}

#[cfg(not(feature = "ablate-k4-decode"))]
pub fn decode(p: &Publication) -> Result<Doc, DecodeError> {
    kind_of(readable(p)?)
}

#[cfg(feature = "ablate-k4-decode")]
pub fn decode(p: &Publication) -> Result<Doc, DecodeError> {
    kind_of(readable_unhashed(p)?)
}

fn kind_of(v: Value) -> Result<Doc, DecodeError> {
    let kind = str_of(&v, key::KIND).ok_or(DecodeError::Kind)?.to_string();
    match kind.as_str() {
        KIND_ROSTER => roster_table(v).map(Doc::Roster),
        KIND_GUILDCARD => card_table(v).map(Doc::GuildCard),
        KIND_JUDGE => judge_table(v).map(Doc::Judge),
        KIND_GUILDAMANAH => covenant_table(v).map(Doc::Covenant),
        _ => Ok(Doc::Unknown(kind)),
    }
}

pub fn kind_read(p: &Publication) -> Result<String, DecodeError> {
    let v = readable(p)?;
    str_of(&v, key::KIND).map(str::to_string).ok_or(DecodeError::Kind)
}

fn placed_kind(p: &Publication) -> Option<String> {
    kind_read(p).ok()
}

#[cfg(not(feature = "ablate-k4-candidate-of"))]
pub fn of_kind(p: &Publication, k: Kind) -> bool {
    placed_kind(p).is_none_or(|s| s.as_bytes().starts_with(k.prefix().as_bytes()))
}

#[cfg(feature = "ablate-k4-candidate-of")]
pub fn of_kind(p: &Publication, k: Kind) -> bool {
    placed_kind(p).is_some_and(|s| s.as_bytes().starts_with(k.prefix().as_bytes()))
}

fn roster_table(v: Value) -> Result<Roster, DecodeError> {
    let guild = hex20_of(&v, key::GUILD).ok_or(DecodeError::RosterGuild)?;
    let chain_id = int_member(&v, key::CHAIN_ID).ok_or(DecodeError::RosterChain)?;
    let issued = int_member(&v, key::ISSUED).ok_or(DecodeError::RosterIssued)?;
    let judges = match v.get(key::JUDGES) {
        Some(Value::Arr(a)) => a.iter().map(element_address).collect::<Option<Vec<_>>>().ok_or(DecodeError::RosterJudges)?,
        _ => return Err(DecodeError::RosterJudges),
    };
    let bench = bench_member(&v)?;
    let unknown_fields = unknown_fields(&v, &ROSTER_TABLE);
    Ok(Roster { guild, chain_id, issued, judges, bench, unknown_fields, raw: v })
}

#[cfg(not(feature = "ablate-k4-tables"))]
fn bench_member(v: &Value) -> Result<Option<Value>, DecodeError> {
    optional(v, key::BENCH, |x| bench_form(x).map(|_| x.clone()), DecodeError::RosterBench)
}

#[cfg(feature = "ablate-k4-tables")]
fn bench_member(v: &Value) -> Result<Option<Value>, DecodeError> {
    Ok(v.get(key::BENCH).cloned())
}

fn card_table(v: Value) -> Result<GuildCard, DecodeError> {
    let guild = hex20_of(&v, key::GUILD).ok_or(DecodeError::GuildcardGuild)?;
    let issued = int_member(&v, key::ISSUED).ok_or(DecodeError::GuildcardIssued)?;
    let name = optional(&v, key::NAME, string_form, DecodeError::GuildcardName)?;
    let home = optional(&v, key::HOME, string_form, DecodeError::GuildcardHome)?;
    let note_md = optional(&v, key::NOTE_MD, string_form, DecodeError::GuildcardNote)?;
    let unknown_fields = unknown_fields(&v, &GUILDCARD_TABLE);
    Ok(GuildCard { guild, issued, name, home, note_md, unknown_fields, raw: v })
}

#[cfg(not(feature = "ablate-k4-judge-table"))]
fn judge_table(v: Value) -> Result<JudgeDoc, DecodeError> {
    let judge = hex20_of(&v, key::JUDGE).ok_or(DecodeError::JudgeJudge)?;
    let issued = int_member(&v, key::ISSUED).ok_or(DecodeError::JudgeIssued)?;
    let entry_id = v.get(key::AMANAH).filter(|a| a.as_obj().is_some()).and_then(|a| hex32_of(a, key::ENTRY_ID)).ok_or(DecodeError::JudgeAmanah)?;
    let ledger = v.get(key::LEDGER).filter(|l| l.as_obj().is_some()).ok_or(DecodeError::JudgeLedger)?;
    let root = hex20_of(ledger, key::ROOT).ok_or(DecodeError::JudgeLedger)?;
    let basis = ledger.get(key::BASIS).filter(|b| basis_form(b)).ok_or(DecodeError::JudgeLedger)?.clone();
    judge_rest(v, judge, issued, entry_id, root, basis)
}

#[cfg(feature = "ablate-k4-judge-table")]
fn judge_table(v: Value) -> Result<JudgeDoc, DecodeError> {
    let judge = hex20_of(&v, key::JUDGE).ok_or(DecodeError::JudgeJudge)?;
    let issued = int_member(&v, key::ISSUED).ok_or(DecodeError::JudgeIssued)?;
    let entry_id = v.get(key::AMANAH).filter(|a| a.as_obj().is_some()).and_then(|a| hex32_of(a, key::ENTRY_ID)).ok_or(DecodeError::JudgeAmanah)?;
    let ledger = v.get(key::LEDGER).filter(|l| l.as_obj().is_some()).ok_or(DecodeError::JudgeLedger)?;
    let root = hex20_of(ledger, key::ROOT).ok_or(DecodeError::JudgeLedger)?;
    let basis = ledger.get(key::BASIS).ok_or(DecodeError::JudgeLedger)?.clone();
    judge_rest(v, judge, issued, entry_id, root, basis)
}

fn judge_rest(v: Value, judge: String, issued: u64, entry_id: String, root: String, basis: Value) -> Result<JudgeDoc, DecodeError> {
    let name = optional(&v, key::NAME, string_form, DecodeError::JudgeName)?;
    let home = optional(&v, key::HOME, string_form, DecodeError::JudgeHome)?;
    let note_md = optional(&v, key::NOTE_MD, string_form, DecodeError::JudgeNote)?;
    let unknown_fields = unknown_fields(&v, &JUDGE_TABLE);
    Ok(JudgeDoc { judge, issued, entry_id, root, basis, name, home, note_md, unknown_fields, raw: v })
}

fn covenant_table(v: Value) -> Result<Covenant, DecodeError> {
    let guild = hex20_of(&v, key::GUILD).ok_or(DecodeError::GuildamanahGuild)?;
    let chain_id = int_member(&v, key::CHAIN_ID).ok_or(DecodeError::GuildamanahChain)?;
    let issued = int_member(&v, key::ISSUED).ok_or(DecodeError::GuildamanahIssued)?;
    let version = int_member(&v, key::VERSION).ok_or(DecodeError::GuildamanahVersion)?;
    let text_md = str_of(&v, key::TEXT_MD).ok_or(DecodeError::GuildamanahText)?.to_string();
    let venues = optional(&v, key::VENUES, venues_form, DecodeError::GuildamanahVenues)?;
    let quotes = optional(&v, key::QUOTES, |x| x.as_obj().map(|_| x.clone()), DecodeError::GuildamanahQuotes)?;
    let sha256 = text_word(&text_md);
    let unknown_fields = unknown_fields(&v, &GUILDAMANAH_TABLE);
    Ok(Covenant { guild, chain_id, issued, version, text_md, sha256, venues, quotes, unknown_fields, raw: v })
}

pub fn text_word(text_md: &str) -> String {
    hexform::encode(&cryptox::sha256(text_md.as_bytes()))
}

impl Roster {
    pub fn bench_view(&self) -> Option<Bench> {
        self.bench.as_ref().and_then(bench_form)
    }
}

impl Logs {
    pub fn publications_of(&self, addr: &str) -> Vec<&Publication> {
        let mut v: Vec<&Publication> = self.publications.iter().filter(|p| p.emitter == addr).collect();
        v.sort_by_key(|p| (p.block_number, p.log_index));
        v
    }

    pub fn active(&self, addr: &str) -> bool {
        self.statuses.iter().filter(|s| s.emitter == addr).max_by_key(|s| (s.block_number, s.log_index)).is_none_or(|s| s.active)
    }

    pub fn candidate_of(&self, addr: &str, k: Kind) -> Option<&Publication> {
        self.publications_of(addr).into_iter().rev().find(|p| of_kind(p, k))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Attempt {
    pub block_number: u64,
    pub log_index: u64,
    pub to: String,
}

#[derive(Clone, Debug, Default)]
pub struct Book {
    root_of: BTreeMap<String, String>,
    head: BTreeMap<String, String>,
    keys: BTreeMap<String, Vec<String>>,
    pending: BTreeMap<String, Declaration>,
    entered: std::collections::BTreeSet<String>,
    taken: std::collections::BTreeSet<(u64, u64)>,
    declarations: Vec<Declaration>,
    idle: Vec<(u64, u64)>,
}

impl Book {
    pub fn of(logs: &Logs) -> Book {
        Book::before(logs, LAST_POSITION, true)
    }

    fn before(logs: &Logs, p: (u64, u64), inclusive: bool) -> Book {
        let at = |bn: u64, li: u64| if inclusive { (bn, li) <= p } else { (bn, li) < p };
        let mut recs: Vec<(u64, u64, Result<&Declaration, &Accession>)> = logs
            .declarations
            .iter()
            .filter(|d| at(d.block_number, d.log_index))
            .map(|d| (d.block_number, d.log_index, Ok(d)))
            .chain(logs.accessions.iter().filter(|x| at(x.block_number, x.log_index)).map(|x| (x.block_number, x.log_index, Err(x))))
            .collect();
        recs.sort_by_key(|r| (r.0, r.1));
        let mut book = Book::default();
        for (bn, li, r) in recs {
            let moved = match r {
                Ok(d) => {
                    book.declarations.push(d.clone());
                    book.bind(d)
                }
                Err(x) => book.count(x),
            };
            if !moved {
                book.idle.push((bn, li));
            }
        }
        book
    }

    fn bind(&mut self, d: &Declaration) -> bool {
        let e = d.emitter.as_str();
        if self.current(e) == e && d.to != ZERO && d.to != e && !self.entered.contains(&d.to) {
            self.pending.insert(e.to_string(), d.clone());
            self.entered.insert(e.to_string());
            return true;
        }
        false
    }

    fn count(&mut self, x: &Accession) -> bool {
        let (e, h) = (x.emitter.as_str(), x.holder.as_str());
        if !self.entered.contains(e) && self.pending_is(h, e) && self.current(h) == h {
            let r = self.root(h);
            self.root_of.insert(e.to_string(), r.clone());
            self.head.insert(r.clone(), e.to_string());
            self.keys.entry(r.clone()).or_insert_with(|| vec![r]).push(e.to_string());
            if let Some(d) = self.pending.remove(h) {
                self.taken.insert((d.block_number, d.log_index));
            }
            self.entered.insert(e.to_string());
            return true;
        }
        false
    }

    #[cfg(not(feature = "ablate-k4-identity"))]
    fn pending_is(&self, holder: &str, e: &str) -> bool {
        self.pending.get(holder).is_some_and(|d| d.to == e)
    }

    #[cfg(feature = "ablate-k4-identity")]
    fn pending_is(&self, holder: &str, e: &str) -> bool {
        let _ = e;
        self.pending.contains_key(holder)
    }

    pub fn root(&self, a: &str) -> String {
        self.root_of.get(a).cloned().unwrap_or_else(|| a.to_string())
    }

    pub fn current(&self, a: &str) -> String {
        let r = self.root(a);
        self.head.get(&r).cloned().unwrap_or(r)
    }

    pub fn record_keys(&self, a: &str) -> Vec<String> {
        let r = self.root(a);
        self.keys.get(&r).cloned().unwrap_or_else(|| vec![r])
    }

    pub fn pending(&self, a: &str) -> Option<&Declaration> {
        self.pending.get(a)
    }

    pub fn entered(&self, a: &str) -> bool {
        self.entered.contains(a)
    }

    pub fn idle(&self) -> &[(u64, u64)] {
        &self.idle
    }

    pub fn identity(&self, a: &str) -> Identity {
        let final_addr = self.current(a);
        let keys = self.record_keys(a);
        let from = keys.iter().position(|k| k == a).unwrap_or(0);
        let to = keys.iter().position(|k| *k == final_addr).unwrap_or(from);
        let trail: Vec<String> = keys.get(from..to.max(from)).unwrap_or_default().to_vec();
        let attempts = self
            .declarations
            .iter()
            .filter(|d| (trail.contains(&d.emitter) || d.emitter == final_addr) && !self.taken.contains(&(d.block_number, d.log_index)))
            .map(|d| Attempt { block_number: d.block_number, log_index: d.log_index, to: d.to.clone() })
            .collect();
        Identity { final_addr, trail, attempts }
    }
}

#[cfg(not(feature = "ablate-k4-current-at"))]
pub fn current_at(logs: &Logs, a: &str, p: (u64, u64)) -> String {
    Book::before(logs, p, false).current(a)
}

#[cfg(feature = "ablate-k4-current-at")]
pub fn current_at(logs: &Logs, a: &str, p: (u64, u64)) -> String {
    Book::before(logs, p, true).current(a)
}

pub fn current(logs: &Logs, a: &str) -> String {
    Book::of(logs).current(a)
}

pub fn record_keys(logs: &Logs, a: &str) -> Vec<String> {
    Book::of(logs).record_keys(a)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Identity {
    pub final_addr: String,
    pub trail: Vec<String>,
    pub attempts: Vec<Attempt>,
}

pub fn resolve_identity(logs: &Logs, addr: &str) -> Identity {
    Book::of(logs).identity(addr)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Followed {
    pub listed: String,
    pub final_addr: String,
    pub trail: Vec<String>,
}

impl Followed {
    pub fn moved(&self) -> bool {
        !self.trail.is_empty()
    }
    pub fn addresses(&self) -> Vec<String> {
        let mut out = self.trail.clone();
        out.push(self.final_addr.clone());
        out
    }
}

pub fn follow(logs: &Logs, addr: &str) -> Followed {
    followed(addr, &resolve_identity(logs, addr))
}

pub fn followed(listed: &str, id: &Identity) -> Followed {
    Followed { listed: listed.to_string(), final_addr: id.final_addr.clone(), trail: id.trail.clone() }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub listed: String,
    pub walk: Identity,
    pub keys: Vec<String>,
    pub named: Option<(String, Vec<String>)>,
}

impl Row {
    pub fn followed(&self) -> Followed {
        followed(&self.listed, &self.walk)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Guild {
    pub guild: String,
    pub trail: Vec<String>,
    pub judges: Vec<Row>,
    pub verifiers: Vec<Row>,
    pub bench: Vec<String>,
    pub protocols: Vec<String>,
    pub issued: u64,
    pub card: CardReading,
    pub covenant: CovenantReading,
    pub roster: Roster,
}

impl Guild {
    pub fn current_covenant(&self) -> Option<&CovenantFace> {
        match &self.covenant {
            CovenantReading::Covenant(c) => Some(c),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    Retired,
    NoDocument,
    Decode(DecodeError),
    UnknownKind(String),
    GuildMismatch,
    ChainMismatch,
}

pub const E_UNKNOWN_KIND: &str = "E_UNKNOWN_KIND";

impl Refusal {
    pub fn name(&self) -> &'static str {
        match self {
            Refusal::Retired => "E_RETIRED",
            Refusal::NoDocument => "E_NO_DOCUMENT",
            Refusal::Decode(d) => d.name(),
            Refusal::UnknownKind(_) => E_UNKNOWN_KIND,
            Refusal::GuildMismatch => "E_GUILD_MISMATCH",
            Refusal::ChainMismatch => "E_CHAIN_MISMATCH",
        }
    }
}

fn roster_at(logs: &Logs, at: &str) -> Result<Roster, Refusal> {
    let p = logs.candidate_of(at, Kind::Roster).ok_or(Refusal::NoDocument)?;
    match decode(p).map_err(Refusal::Decode)? {
        Doc::Roster(r) => Ok(r),
        Doc::Unknown(k) => Err(Refusal::UnknownKind(k)),
        Doc::GuildCard(_) | Doc::Judge(_) | Doc::Covenant(_) => Err(Refusal::NoDocument),
    }
}

#[cfg(not(feature = "ablate-k4-retired"))]
fn retired(logs: &Logs, at: &str) -> bool {
    !logs.active(at)
}

#[cfg(feature = "ablate-k4-retired")]
fn retired(logs: &Logs, at: &str) -> bool {
    let _ = (logs, at);
    false
}

#[cfg(not(feature = "ablate-k4-guild"))]
fn other_chain(roster: &Roster, chain: u64) -> bool {
    roster.chain_id != chain
}

#[cfg(feature = "ablate-k4-guild")]
fn other_chain(roster: &Roster, chain: u64) -> bool {
    let _ = (roster, chain);
    false
}

pub fn guild_of(logs: &Logs, chain: u64, g: &str) -> Result<Guild, Refusal> {
    guild_in(logs, &Book::of(logs), chain, g)
}

fn guild_in(logs: &Logs, book: &Book, chain: u64, g: &str) -> Result<Guild, Refusal> {
    let id = book.identity(g);
    let at = id.final_addr;
    if retired(logs, &at) {
        return Err(Refusal::Retired);
    }
    let roster = roster_at(logs, &at)?;
    if roster.guild != at {
        return Err(Refusal::GuildMismatch);
    }
    if other_chain(&roster, chain) {
        return Err(Refusal::ChainMismatch);
    }
    Ok(rows_of(logs, book, chain, at, id.trail, roster))
}

fn rows_of(logs: &Logs, book: &Book, chain: u64, guild: String, trail: Vec<String>, roster: Roster) -> Guild {
    let row = |listed: &str, named: Option<(String, Vec<String>)>| Row { listed: listed.to_string(), walk: book.identity(listed), keys: book.record_keys(listed), named };
    let judges: Vec<Row> = roster.judges.iter().map(|listed| row(listed, None)).collect();
    let view = roster.bench_view();
    let verifiers: Vec<Row> = view.as_ref().map(|b| b.verifiers.iter().map(|v| row(&v.addr, v.named.clone())).collect()).unwrap_or_default();
    let bench = bytewise_set(verifiers.iter().flat_map(|r| bench_keys(r).into_iter()));
    let protocols = view.map(|b| b.protocols).unwrap_or_default();
    let card = guild_card_of(logs, &guild);
    let covenant = covenant_of(logs, chain, &guild);
    Guild { guild, trail, judges, verifiers, bench, protocols, issued: roster.issued, card, covenant, roster }
}

#[cfg(not(feature = "ablate-k4-bench"))]
fn bench_keys(r: &Row) -> Vec<String> {
    r.keys.clone()
}

#[cfg(feature = "ablate-k4-bench")]
fn bench_keys(r: &Row) -> Vec<String> {
    followed(&r.listed, &r.walk).addresses()
}

fn bytewise_set(addrs: impl Iterator<Item = String>) -> Vec<String> {
    let mut out: Vec<String> = addrs.collect();
    out.sort_by(|a, b| a.as_bytes().cmp(b.as_bytes()));
    out.dedup();
    out
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CovenantFace {
    pub word: String,
    pub block_number: u64,
    pub version: u64,
    pub sha256: String,
    pub venues: Option<Vec<Venue>>,
    pub quotes: Option<Value>,
    pub covenant: Covenant,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CovenantReading {
    None,
    Stop(&'static str),
    Covenant(Box<CovenantFace>),
}

pub const E_GUILDAMANAH_GUILD_MISMATCH: &str = "E_GUILDAMANAH_GUILD_MISMATCH";
pub const E_GUILDAMANAH_CHAIN_MISMATCH: &str = "E_GUILDAMANAH_CHAIN_MISMATCH";

#[cfg(not(feature = "ablate-k4-covenant"))]
pub fn covenant_of(logs: &Logs, chain: u64, g: &str) -> CovenantReading {
    let Some(p) = logs.candidate_of(g, Kind::Guildamanah) else { return CovenantReading::None };
    let c = match decode(p) {
        Err(e) => return CovenantReading::Stop(e.name()),
        Ok(Doc::Covenant(c)) => c,
        Ok(_) => return CovenantReading::Stop(E_UNKNOWN_KIND),
    };
    if c.guild != g {
        return CovenantReading::Stop(E_GUILDAMANAH_GUILD_MISMATCH);
    }
    if c.chain_id != chain {
        return CovenantReading::Stop(E_GUILDAMANAH_CHAIN_MISMATCH);
    }
    covenant_face(p, c)
}

#[cfg(feature = "ablate-k4-covenant")]
pub fn covenant_of(logs: &Logs, chain: u64, g: &str) -> CovenantReading {
    let Some(p) = logs.candidate_of(g, Kind::Guildamanah) else { return CovenantReading::None };
    let c = match decode(p) {
        Err(e) => return CovenantReading::Stop(e.name()),
        Ok(Doc::Covenant(c)) => c,
        Ok(_) => return CovenantReading::Stop(E_UNKNOWN_KIND),
    };
    if c.chain_id != chain {
        return CovenantReading::Stop(E_GUILDAMANAH_CHAIN_MISMATCH);
    }
    covenant_face(p, c)
}

fn covenant_face(p: &Publication, c: Covenant) -> CovenantReading {
    CovenantReading::Covenant(Box::new(CovenantFace { word: p.word.clone(), block_number: p.block_number, version: c.version, sha256: c.sha256.clone(), venues: c.venues.clone(), quotes: c.quotes.clone(), covenant: c }))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CardReading {
    None,
    Unread(&'static str),
    Mismatch,
    Card { word: String, block_number: u64, document: Box<GuildCard> },
}

pub const CARD: &str = "CARD";
pub const CARD_NONE: &str = "CARD_NONE";
pub const CARD_UNREAD: &str = "CARD_UNREAD";
pub const CARD_MISMATCH: &str = "CARD_MISMATCH";

impl CardReading {
    pub const fn name(&self) -> &'static str {
        match self {
            CardReading::None => CARD_NONE,
            CardReading::Unread(_) => CARD_UNREAD,
            CardReading::Mismatch => CARD_MISMATCH,
            CardReading::Card { .. } => CARD,
        }
    }
}

#[cfg(not(feature = "ablate-k4-guild-card"))]
pub fn guild_card_of(logs: &Logs, g: &str) -> CardReading {
    let Some(p) = logs.candidate_of(g, Kind::Guildcard) else { return CardReading::None };
    let c = match decode(p) {
        Err(e) => return CardReading::Unread(e.name()),
        Ok(Doc::GuildCard(c)) => c,
        Ok(_) => return CardReading::Unread(E_UNKNOWN_KIND),
    };
    if c.guild != g {
        return CardReading::Mismatch;
    }
    CardReading::Card { word: p.word.clone(), block_number: p.block_number, document: Box::new(c) }
}

#[cfg(feature = "ablate-k4-guild-card")]
pub fn guild_card_of(logs: &Logs, g: &str) -> CardReading {
    let Some(p) = logs.candidate_of(g, Kind::Guildcard) else { return CardReading::None };
    match decode(p) {
        Err(e) => CardReading::Unread(e.name()),
        Ok(Doc::GuildCard(c)) => CardReading::Card { word: p.word.clone(), block_number: p.block_number, document: Box::new(c) },
        Ok(_) => CardReading::Unread(E_UNKNOWN_KIND),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum JudgeReading {
    None,
    Unread(&'static str),
    Mismatch,
    Judge { word: String, block_number: u64, document: Box<JudgeDoc> },
}

pub const JUDGE: &str = "JUDGE";
pub const JUDGE_NONE: &str = "JUDGE_NONE";
pub const JUDGE_UNREAD: &str = "JUDGE_UNREAD";
pub const JUDGE_MISMATCH: &str = "JUDGE_MISMATCH";

impl JudgeReading {
    pub const fn name(&self) -> &'static str {
        match self {
            JudgeReading::None => JUDGE_NONE,
            JudgeReading::Unread(_) => JUDGE_UNREAD,
            JudgeReading::Mismatch => JUDGE_MISMATCH,
            JudgeReading::Judge { .. } => JUDGE,
        }
    }
}

pub fn judge_of(logs: &Logs, a: &str) -> JudgeReading {
    let Some(p) = logs.candidate_of(a, Kind::Judge) else { return JudgeReading::None };
    let d = match decode(p) {
        Err(e) => return JudgeReading::Unread(e.name()),
        Ok(Doc::Judge(d)) => d,
        Ok(_) => return JudgeReading::Unread(E_UNKNOWN_KIND),
    };
    if d.judge != a {
        return JudgeReading::Mismatch;
    }
    JudgeReading::Judge { word: p.word.clone(), block_number: p.block_number, document: Box::new(d) }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedJudge {
    pub final_addr: String,
    pub trail: Vec<String>,
    pub active: bool,
    pub judge: JudgeReading,
}

pub fn resolve_judge(logs: &Logs, a: &str) -> ResolvedJudge {
    let id = resolve_identity(logs, a);
    let judge = judge_of(logs, &id.final_addr);
    ResolvedJudge { active: logs.active(&id.final_addr), final_addr: id.final_addr, trail: id.trail, judge }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum QuoteReading {
    Quote { key: String, quote: String },
    Form { key: String },
    None,
}

pub const QUOTE: &str = "QUOTE";
pub const QUOTE_NONE: &str = "QUOTE_NONE";
pub const E_QUOTE_FORM: &str = "E_QUOTE_FORM";

impl QuoteReading {
    pub const fn name(&self) -> &'static str {
        match self {
            QuoteReading::Quote { .. } => QUOTE,
            QuoteReading::Form { .. } => E_QUOTE_FORM,
            QuoteReading::None => QUOTE_NONE,
        }
    }
}

pub fn quote_spelling(s: &str) -> bool {
    s.strip_prefix("0x").is_some_and(|d| d.len() % 2 == 0 && d.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)))
}

#[cfg(not(feature = "ablate-k4-quote"))]
pub fn quote_order(chain_id: u64, contract: &str, code_hash: &str, token: Option<&str>) -> Vec<String> {
    let mut keys = Vec::with_capacity(5);
    if let Some(t) = token {
        keys.push(format!("{chain_id}:{contract}:{t}"));
    }
    keys.push(format!("{chain_id}:{contract}"));
    if let Some(t) = token {
        keys.push(format!("{chain_id}:{code_hash}:{t}"));
    }
    keys.push(format!("{chain_id}:{code_hash}"));
    keys.push(chain_id.to_string());
    keys
}

#[cfg(feature = "ablate-k4-quote")]
pub fn quote_order(chain_id: u64, contract: &str, code_hash: &str, token: Option<&str>) -> Vec<String> {
    let mut keys = Vec::with_capacity(5);
    keys.push(format!("{chain_id}:{contract}"));
    if let Some(t) = token {
        keys.push(format!("{chain_id}:{contract}:{t}"));
        keys.push(format!("{chain_id}:{code_hash}:{t}"));
    }
    keys.push(format!("{chain_id}:{code_hash}"));
    keys.push(chain_id.to_string());
    keys
}

pub fn quote_of(q: &Value, chain_id: u64, contract: &str, code_hash: &str, token: Option<&str>) -> QuoteReading {
    for k in quote_order(chain_id, contract, code_hash, token) {
        if let Some(v) = q.get(&k) {
            return match v.as_str().filter(|s| quote_spelling(s)) {
                Some(s) => QuoteReading::Quote { key: k, quote: s.to_string() },
                None => QuoteReading::Form { key: k },
            };
        }
    }
    QuoteReading::None
}

pub fn pointer(s: &str) -> Option<(u64, &str)> {
    let (chain, addr) = s.strip_prefix(POINTER_PREFIX)?.split_once(':')?;
    Some((int_spelling(chain)?, addr)).filter(|_| hexform::is_hex20(addr))
}

pub fn pointer_string(chain: u64, addr: &str) -> String {
    format!("{POINTER_PREFIX}{chain}:{addr}")
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuoteKey {
    pub chain: u64,
    pub item: QuoteItem,
    pub token: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum QuoteItem {
    Address(String),
    Standard(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuoteKeyError {
    Parts,
    Chain,
    Item,
    Token,
}

impl QuoteKeyError {
    pub fn name(&self) -> &'static str {
        match self {
            QuoteKeyError::Parts => "E_QUOTE_KEY_PARTS",
            QuoteKeyError::Chain => "E_QUOTE_KEY_CHAIN",
            QuoteKeyError::Item => "E_QUOTE_KEY_ITEM",
            QuoteKeyError::Token => "E_QUOTE_KEY_TOKEN",
        }
    }
}

pub fn quote_key(s: &str) -> Result<QuoteKey, QuoteKeyError> {
    let parts: Vec<&str> = s.split(':').collect();
    if !(parts.len() == 2 || parts.len() == 3) || parts.iter().any(|p| p.is_empty()) {
        return Err(QuoteKeyError::Parts);
    }
    let chain = int_spelling(parts[0]).ok_or(QuoteKeyError::Chain)?;
    let item = if hexform::is_hex20(parts[1]) {
        QuoteItem::Address(parts[1].to_string())
    } else if hexform::is_hex32(parts[1]) {
        QuoteItem::Standard(parts[1].to_string())
    } else {
        return Err(QuoteKeyError::Item);
    };
    let token = match parts.get(2) {
        None => None,
        Some(t) if hexform::is_hex20(t) => Some((*t).to_string()),
        Some(_) => return Err(QuoteKeyError::Token),
    };
    Ok(QuoteKey { chain, item, token })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VenueKey {
    Chain(u64),
    Item(QuoteKey),
}

pub fn venue_key(s: &str) -> Result<VenueKey, QuoteKeyError> {
    if s.contains(':') {
        return quote_key(s).map(VenueKey::Item);
    }
    if s.is_empty() {
        return Err(QuoteKeyError::Parts);
    }
    int_spelling(s).map(VenueKey::Chain).ok_or(QuoteKeyError::Chain)
}

pub fn quotes_venue(q: &Value, chain: u64, contract: &str, code_hash: Option<&str>) -> bool {
    let Value::Obj(keys) = q else { return false };
    keys.iter().any(|(k, _)| match venue_key(k) {
        Ok(VenueKey::Chain(c)) => c == chain,
        Ok(VenueKey::Item(k)) if k.chain == chain => match k.item {
            QuoteItem::Address(a) => a.eq_ignore_ascii_case(contract),
            QuoteItem::Standard(h) => code_hash.is_some_and(|c| h.eq_ignore_ascii_case(c)),
        },
        _ => false,
    })
}

pub fn quote_key_string(chain: u64, item: &QuoteItem, token: Option<&str>) -> String {
    let middle = match item {
        QuoteItem::Address(a) => a.as_str(),
        QuoteItem::Standard(h) => h.as_str(),
    };
    match token {
        Some(t) => format!("{chain}:{middle}:{t}"),
        None => format!("{chain}:{middle}"),
    }
}

pub fn quote_keys_address(chain: u64, contract: &str, token: &str) -> [String; 2] {
    let item = QuoteItem::Address(contract.to_string());
    [quote_key_string(chain, &item, Some(token)), quote_key_string(chain, &item, None)]
}

pub fn quote_keys_standard(chain: u64, code_hash: &str, token: &str) -> [String; 2] {
    let item = QuoteItem::Standard(code_hash.to_string());
    [quote_key_string(chain, &item, Some(token)), quote_key_string(chain, &item, None)]
}

pub const QUOTE_KEYS_ANY: &str = "any";
pub const QUOTE_KEYS_TOKEN: &str = "token";
pub const QUOTE_KEYS: [&str; 2] = [QUOTE_KEYS_TOKEN, QUOTE_KEYS_ANY];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum QuoteKeys {
    #[default]
    Any,
    Token,
}

impl QuoteKeys {
    #[cfg(not(feature = "ablate-j5-quote-outside"))]
    pub fn of(declared: Option<&str>) -> Option<QuoteKeys> {
        match declared {
            None => Some(QuoteKeys::Any),
            Some(QUOTE_KEYS_ANY) => Some(QuoteKeys::Any),
            Some(QUOTE_KEYS_TOKEN) => Some(QuoteKeys::Token),
            Some(_) => None,
        }
    }

    #[cfg(feature = "ablate-j5-quote-outside")]
    pub fn of(declared: Option<&str>) -> Option<QuoteKeys> {
        match declared {
            Some(QUOTE_KEYS_TOKEN) => Some(QuoteKeys::Token),
            _ => Some(QuoteKeys::Any),
        }
    }

    #[cfg(not(feature = "ablate-j5-quote-narrowed"))]
    pub fn takes(self, key: &str) -> bool {
        match self {
            QuoteKeys::Any => true,
            QuoteKeys::Token => matches!(quote_key(key), Ok(k) if k.token.is_some()),
        }
    }

    #[cfg(feature = "ablate-j5-quote-narrowed")]
    pub fn takes(self, key: &str) -> bool {
        let _ = (self, key);
        true
    }
}

pub fn quote_keys_of(chain: u64, item: &QuoteItem, token: &str, keys: QuoteKeys) -> Vec<String> {
    [quote_key_string(chain, item, Some(token)), quote_key_string(chain, item, None)].into_iter().filter(|k| keys.takes(k)).collect()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BenchThree {
    Null,
    Unresolved,
    Sorted(Vec<String>),
}

pub fn bench_value(logs: &Logs, chain: u64, b: &Value) -> BenchThree {
    match b {
        Value::Null => BenchThree::Null,
        Value::Str(s) => match pointer(s) {
            Some((c, addr)) if c == chain => guild_of(logs, chain, addr).map_or(BenchThree::Unresolved, |g| BenchThree::Sorted(g.bench)),
            _ => BenchThree::Unresolved,
        },
        Value::Arr(_) => bench_array(logs, b),
        _ => BenchThree::Unresolved,
    }
}

pub fn bench_array(logs: &Logs, b: &Value) -> BenchThree {
    let Value::Arr(a) = b else { return BenchThree::Unresolved };
    match a.iter().map(|e| e.as_str().filter(|s| hexform::is_hex20(s))).collect::<Option<Vec<_>>>() {
        Some(list) => {
            let book = Book::of(logs);
            BenchThree::Sorted(bytewise_set(list.iter().flat_map(|e| {
                let row = Row { listed: e.to_string(), walk: book.identity(e), keys: book.record_keys(e), named: None };
                bench_keys(&row).into_iter()
            })))
        }
        None => BenchThree::Unresolved,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PointerResult {
    NotPointer,
    OtherChain,
    Guild(Result<Guild, Refusal>),
}

impl PointerResult {
    pub const E_POINTER: &'static str = "E_POINTER";
    pub const E_POINTER_CHAIN: &'static str = "E_POINTER_CHAIN";
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Candidates {
    pub list: Vec<String>,
    pub per_pointer: Vec<(String, PointerResult)>,
}

pub fn candidates(logs: &Logs, chain: u64, pointers: &[String], allow: &[String], deny: &[String]) -> Candidates {
    let book = Book::of(logs);
    let mut list: Vec<String> = Vec::new();
    let mut per_pointer = Vec::new();
    for s in pointers {
        let result = match pointer(s) {
            None => PointerResult::NotPointer,
            Some((c, _)) if c != chain => PointerResult::OtherChain,
            Some((_, addr)) => PointerResult::Guild(guild_in(logs, &book, chain, addr)),
        };
        if let PointerResult::Guild(Ok(g)) = &result {
            for r in &g.judges {
                if !denied(r, deny) && !list.contains(&r.walk.final_addr) {
                    list.push(r.walk.final_addr.clone());
                }
            }
        }
        per_pointer.push((s.clone(), result));
    }
    for a in allow {
        if !list.contains(a) {
            list.push(a.clone());
        }
    }
    Candidates { list, per_pointer }
}

#[cfg(not(feature = "ablate-k4-candidates"))]
fn denied(r: &Row, deny: &[String]) -> bool {
    r.keys.iter().any(|k| deny.contains(k))
}

#[cfg(feature = "ablate-k4-candidates")]
fn denied(r: &Row, deny: &[String]) -> bool {
    r.followed().addresses().iter().any(|k| deny.contains(k))
}

pub fn bench_three(logs: &Logs, pointer: Option<(u64, &str)>) -> BenchThree {
    match pointer {
        None => BenchThree::Null,
        Some((chain, guild)) => bench_value(logs, chain, &Value::Str(pointer_string(chain, guild))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn publish(emitter: &str, block: u64, idx: u64, doc: &str) -> Publication {
        Publication::of(emitter, block, idx, doc.as_bytes())
    }
    fn a(n: u8) -> String {
        format!("0x{}", format!("{:02x}", n).repeat(20))
    }
    fn declare(from: &str, to: &str, block: u64, idx: u64) -> Declaration {
        Declaration { emitter: from.to_string(), block_number: block, log_index: idx, to: to.to_string() }
    }
    fn accede(to: &str, holder: &str, block: u64, idx: u64) -> Accession {
        Accession { emitter: to.to_string(), block_number: block, log_index: idx, holder: holder.to_string(), root: holder.to_string() }
    }
    fn hand(logs: &mut Logs, from: &str, to: &str, block: u64) {
        logs.declarations.push(declare(from, to, block, 0));
        logs.accessions.push(accede(to, from, block, 1));
    }
    fn basis(sender: &str) -> String {
        format!(r#"{{"chains":[{{"chainId":1,"fromBlock":0,"toBlock":9,"registries":["{}"],"senders":["{sender}"]}}]}}"#, a(0xee))
    }
    fn judge_doc(judge: &str, entry: &str, basis: &str) -> String {
        format!(r#"{{"kind":"galeed.judge/1","judge":"{judge}","issued":1,"amanah":{{"entry_id":"{entry}"}},"ledger":{{"root":"{judge}","basis":{basis}}}}}"#)
    }
    fn h(n: u8) -> String {
        format!("0x{}", format!("{:02x}", n).repeat(32))
    }

    #[test]
    fn decode_order_and_tables() {
        let g = a(1);
        let ok = format!(r#"{{"kind":"galeed.roster/1","guild":"{g}","chainId":1,"issued":10,"judges":["{}"],"zz":1,"aa":2}}"#, a(2));
        match decode(&publish(&g, 1, 0, &ok)) {
            Ok(Doc::Roster(r)) => assert_eq!(r.unknown_fields, vec!["aa".to_string(), "zz".to_string()]),
            other => panic!("{other:?}"),
        }
        let upper = format!(r#"{{"kind":"galeed.roster/1","guild":"{}","chainId":1,"issued":10,"judges":[]}}"#, a(0xab).to_ascii_uppercase().replacen("0X", "0x", 1));
        assert_eq!(decode(&publish(&g, 1, 0, &upper)), Err(DecodeError::RosterGuild), "大小写永不归一");
        let bad_bench = format!(r#"{{"kind":"galeed.roster/1","guild":"{g}","chainId":1,"issued":10,"judges":[],"bench":["{}"]}}"#, a(5));
        assert_eq!(decode(&publish(&g, 1, 0, &bad_bench)), Err(DecodeError::RosterBench));
        let mut p = publish(&g, 1, 0, &ok);
        p.word = h(0);
        assert_eq!(decode(&p), Err(DecodeError::Hash), "第一步:字是文书字节的 keccak");
        assert_eq!(decode(&publish(&g, 1, 0, "[1]")), Err(DecodeError::Json), "根不是对象与读不成同一枚");
        assert_eq!(decode(&publish(&g, 1, 0, r#"{"kind":1}"#)), Err(DecodeError::Kind));
        let old_succ = format!(r#"{{"kind":"galeed.succession/1","from":"{g}","to":"{}","chainId":1,"issued":1}}"#, a(2));
        assert_eq!(decode(&publish(&g, 1, 0, &old_succ)), Ok(Doc::Unknown("galeed.succession/1".into())));
        let three = format!(r#"{{"kind":"galeed.roster/1","guild":"{g}","chainId":1,"issued":10,"judges":[],"expires":"soon","name":1,"terms":null}}"#);
        assert!(matches!(decode(&publish(&g, 1, 0, &three)), Ok(Doc::Roster(r)) if r.unknown_fields == vec!["expires".to_string(), "name".into(), "terms".into()]));
        let card = format!(r#"{{"kind":"galeed.guildcard/1","guild":"{g}","issued":3,"home":"https://x","z":1}}"#);
        assert!(matches!(decode(&publish(&g, 1, 0, &card)), Ok(Doc::GuildCard(c)) if c.home.as_deref() == Some("https://x") && c.unknown_fields == vec!["z".to_string()]));
        assert_eq!(decode(&publish(&g, 1, 0, &card.replace(r#""issued":3"#, r#""issued":"3""#))), Err(DecodeError::GuildcardIssued));
        assert_eq!(decode(&publish(&g, 1, 0, &card.replace(r#""home":"https://x""#, r#""note_md":2"#))), Err(DecodeError::GuildcardNote));
        assert_eq!(decode(&publish(&g, 1, 0, r#"{"kind":"galeed.roster/2"}"#)), Ok(Doc::Unknown("galeed.roster/2".into())));
        let old = format!(r#"{{"kind":"galeed.roster/1","guild":"{g}","chainId":1,"issued":10,"judges":[],"guildTerms":{{"version":1}}}}"#);
        assert!(matches!(decode(&publish(&g, 1, 0, &old)), Ok(Doc::Roster(r)) if r.unknown_fields == vec!["guildTerms".to_string()]));
    }

    #[test]
    fn the_judge_document_table_decides_in_order_and_the_core_judges_its_basis() {
        let j = a(3);
        let good = judge_doc(&j, &h(7), &basis(&j));
        let Ok(Doc::Judge(d)) = decode(&publish(&j, 1, 0, &good)) else { panic!("良构的判官文档") };
        assert_eq!((d.entry_id.as_str(), d.root.as_str()), (h(7).as_str(), j.as_str()));
        let unsorted = format!(r#"{{"chains":[{{"chainId":1,"fromBlock":0,"toBlock":9,"registries":["{}"],"senders":["{}","{}"]}}]}}"#, a(0xee), a(9), a(8));
        assert_eq!(decode(&publish(&j, 1, 0, &judge_doc(&j, &h(7), &unsorted))), Err(DecodeError::JudgeLedger), "核心判基准:senders 不升序");
        let bare_tx = format!(r#"{{"bareTx":[],"chains":[]}}"#);
        assert_eq!(decode(&publish(&j, 1, 0, &judge_doc(&j, &h(7), &bare_tx))), Err(DecodeError::JudgeLedger), "旧基准成员在形外");
        assert_eq!(decode(&publish(&j, 1, 0, &judge_doc(&j, "0x12", &basis(&j)))), Err(DecodeError::JudgeAmanah));
        assert_eq!(decode(&publish(&j, 1, 0, &good.replace(r#""issued":1"#, r#""issued":"1""#))), Err(DecodeError::JudgeIssued));
        let named = good.replacen('{', r#"{"home":3,"#, 1);
        assert_eq!(decode(&publish(&j, 1, 0, &named)), Err(DecodeError::JudgeHome));
    }

    #[test]
    fn the_covenant_table_computes_its_word_from_the_text() {
        let g = a(1);
        let text = "池席约法 · 全文";
        let doc = format!(r#"{{"kind":"galeed.guildamanah/1","guild":"{g}","chainId":1,"issued":1,"version":2,"text_md":"{text}","quotes":{{"1":"0x"}},"venues":[{{"chainId":1,"contract":"{}","codeHash":"{}","x":1}}]}}"#, a(4), h(5));
        let Ok(Doc::Covenant(c)) = decode(&publish(&g, 1, 0, &doc)) else { panic!("良构的行会判法") };
        assert_eq!(c.sha256, hexform::encode(&cryptox::sha256(text.as_bytes())), "词由正文现算");
        assert_eq!(c.venues.as_ref().map(Vec::len), Some(1));
        assert_eq!(decode(&publish(&g, 1, 0, &doc.replace(r#""quotes":{"1":"0x"}"#, r#""quotes":[]"#))), Err(DecodeError::GuildamanahQuotes));
        assert_eq!(decode(&publish(&g, 1, 0, &doc.replace(r#""version":2"#, r#""version":null"#))), Err(DecodeError::GuildamanahVersion));
    }

    #[test]
    fn candidate_of_selects_by_kind_and_an_unplaced_publication_is_every_kind() {
        let g = a(1);
        let roster = format!(r#"{{"kind":"galeed.roster/1","guild":"{g}","chainId":1,"issued":10,"judges":[]}}"#);
        let card = judge_doc(&g, &h(7), &basis(&g));
        let mut logs = Logs { publications: vec![publish(&g, 1, 0, &roster), publish(&g, 2, 0, &card)], ..Logs::default() };
        assert!(guild_of(&logs, 1, &g).is_ok(), "别种文书不挡名册");
        assert!(matches!(judge_of(&logs, &g), JudgeReading::Judge { .. }), "一址多种,各读各的");
        let mut junk = publish(&g, 3, 0, &roster);
        junk.word = h(0);
        logs.publications.push(junk);
        assert_eq!(guild_of(&logs, 1, &g).err(), Some(Refusal::Decode(DecodeError::Hash)), "读不出的挡所有 kind");
        assert_eq!(judge_of(&logs, &g), JudgeReading::Unread("E_HASH"));
        let only_card = Logs { publications: vec![publish(&a(3), 1, 0, &judge_doc(&a(3), &h(7), &basis(&a(3))))], ..Logs::default() };
        assert_eq!(guild_of(&only_card, 1, &a(3)).err(), Some(Refusal::NoDocument));
    }

    #[test]
    fn judge_resolution_follows_the_record_and_reads_no_clock() {
        let (old, new) = (a(3), a(4));
        let mut logs = Logs { publications: vec![publish(&new, 2, 0, &judge_doc(&new, &h(7), &basis(&new))), publish(&a(5), 3, 0, &judge_doc(&a(6), &h(7), &basis(&a(6))))], ..Logs::default() };
        hand(&mut logs, &old, &new, 1);
        let r = resolve_judge(&logs, &old);
        assert_eq!((r.final_addr.as_str(), r.trail.as_slice(), r.active), (new.as_str(), [old.clone()].as_slice(), true));
        assert_eq!(r.judge.name(), JUDGE);
        assert_eq!(judge_of(&logs, &a(5)), JudgeReading::Mismatch, "陌生人的名片");
        assert_eq!(judge_of(&logs, &a(9)), JudgeReading::None);
    }

    #[test]
    fn the_replay_binds_counts_and_answers_every_record() {
        let (r0, k1, k2, x) = (a(1), a(2), a(3), a(9));
        let mut logs = Logs::default();
        logs.declarations.push(declare(&r0, &x, 1, 0));
        assert_eq!(current(&logs, &r0), r0, "声明不动记录");
        assert_eq!(Book::of(&logs).pending(&r0).map(|d| d.to.clone()), Some(x.clone()));
        logs.declarations.push(declare(&r0, &k1, 2, 0));
        logs.accessions.push(accede(&x, &r0, 3, 0));
        assert_eq!(current(&logs, &r0), r0, "被替换的声明之所指不能承接");
        logs.accessions.push(accede(&k1, &r0, 4, 0));
        assert_eq!(current(&logs, &r0), k1);
        hand(&mut logs, &k1, &k2, 5);
        logs.declarations.push(declare(&k2, &r0, 6, 0));
        let book = Book::of(&logs);
        assert_eq!(book.current(&k1), k2);
        assert!(book.pending(&k2).is_none(), "入过簿的钥不再被点名");
        assert_eq!(book.record_keys(&k2), vec![r0.clone(), k1.clone(), k2.clone()]);
        let id = resolve_identity(&logs, &k1);
        assert_eq!((id.final_addr.as_str(), id.trail.as_slice()), (k2.as_str(), [k1.clone()].as_slice()), "trail 从所问之址起");
        let at: Vec<(u64, String)> = id.attempts.iter().map(|t| (t.block_number, t.to.clone())).collect();
        assert_eq!(at, vec![(6, r0.clone())], "被承接取走的声明不算尝试;未绑定的照记");
        assert_eq!(resolve_identity(&logs, &r0).attempts.len(), 2, "根的尝试含被替换的声明");
        assert_eq!(book.idle(), &[(3, 0), (6, 0)], "不绑不计的两条");
        assert_eq!(current_at(&logs, &r0, (4, 0)), r0);
        assert_eq!(current_at(&logs, &r0, (4, 1)), k1);
        assert_eq!(current_at(&logs, &r0, LAST_POSITION), k2, "末位之前的都读");
        logs.declarations.push(declare(&k2, &x, LAST_POSITION.0, LAST_POSITION.1 - 1));
        logs.accessions.push(accede(&x, &k2, LAST_POSITION.0, LAST_POSITION.1));
        assert_eq!(current_at(&logs, &r0, LAST_POSITION), k2, "末位上的记录 currentAt 不读");
        assert_eq!(current(&logs, &r0), x, "current 连末位上的记录也读");
    }

    #[test]
    fn retire_resume_and_card() {
        let g = a(1);
        let r = format!(r#"{{"kind":"galeed.roster/1","guild":"{g}","chainId":1,"issued":10,"judges":["{}","{}"]}}"#, a(6), a(2));
        let mut logs = Logs { publications: vec![publish(&g, 5, 0, &r)], ..Logs::default() };
        let got = guild_of(&logs, 1, &g).unwrap();
        assert_eq!((got.issued, got.card.name(), &got.covenant), (10, CARD_NONE, &CovenantReading::None));
        assert_eq!(guild_of(&logs, 2, &g).err(), Some(Refusal::ChainMismatch));
        logs.publications.push(publish(&g, 8, 0, &format!(r#"{{"kind":"galeed.guildcard/1","guild":"{}","issued":1}}"#, a(7))));
        assert_eq!(guild_of(&logs, 1, &g).unwrap().card, CardReading::Mismatch);
        logs.statuses.push(Status { emitter: g.clone(), block_number: 6, log_index: 0, active: false });
        assert_eq!(guild_of(&logs, 1, &g).err(), Some(Refusal::Retired));
        logs.statuses.push(Status { emitter: g.clone(), block_number: 7, log_index: 0, active: true });
        assert!(guild_of(&logs, 1, &g).is_ok(), "复业");
    }

    #[test]
    fn bench_and_deny_reach_every_key_of_the_record() {
        let g = a(1);
        let roster = format!(r#"{{"kind":"galeed.roster/1","guild":"{g}","chainId":1,"issued":10,"judges":["{}","{}"]}}"#, a(3), a(7));
        let mut logs = Logs { publications: vec![publish(&g, 1, 0, &roster)], ..Logs::default() };
        hand(&mut logs, &a(2), &a(3), 2);
        let c = candidates(&logs, 1, &[pointer_string(1, &g), "galeed:guild:01:x".into(), pointer_string(2, &g)], &[a(8)], &[a(2)]);
        assert_eq!(c.list, vec![a(7), a(8)], "deny 命中所列之址之前的钥;allow 在后");
        assert!(matches!(c.per_pointer[1].1, PointerResult::NotPointer));
        assert!(matches!(c.per_pointer[2].1, PointerResult::OtherChain));
        assert_eq!(bench_value(&logs, 1, &Value::Arr(vec![Value::Str(a(3))])), BenchThree::Sorted(vec![a(2), a(3)]), "所列之址之前的钥也在席");
        assert_eq!(bench_value(&logs, 1, &Value::Bool(true)), BenchThree::Unresolved);
        assert_eq!(bench_three(&logs, None), BenchThree::Null);
        let f = follow(&logs, &a(2));
        assert_eq!((f.final_addr.as_str(), f.moved(), f.addresses()), (a(3).as_str(), true, vec![a(2), a(3)]));
    }

    #[test]
    fn quote_of_tries_five_keys_address_before_code_token_before_none() {
        let (c, h32, t) = (a(0xaa), h(0x11), a(0xbb));
        let q = |m: &[(&str, &str)]| Value::Obj(m.iter().map(|(k, v)| ((*k).to_string(), Value::Str((*v).to_string()))).collect());
        let all = q(&[("1", "0x01"), (&format!("1:{h32}"), "0x02"), (&format!("1:{h32}:{t}"), "0x03"), (&format!("1:{c}"), "0x04"), (&format!("1:{c}:{t}"), "0x05")]);
        assert_eq!(quote_of(&all, 1, &c, &h32, Some(&t)), QuoteReading::Quote { key: format!("1:{c}:{t}"), quote: "0x05".into() });
        assert_eq!(quote_of(&all, 1, &c, &h32, None), QuoteReading::Quote { key: format!("1:{c}"), quote: "0x04".into() }, "不带币即跳过带币的键");
        assert_eq!(quote_of(&q(&[("1", "0x")]), 1, &c, &h32, Some(&t)), QuoteReading::Quote { key: "1".into(), quote: "0x".into() }, "裸链键在末;0x 是有报价");
        assert_eq!(quote_of(&q(&[(&format!("1:{h32}"), "0xA1")]), 1, &c, &h32, None), QuoteReading::Form { key: format!("1:{h32}") });
        assert_eq!(quote_of(&q(&[("2", "0x01")]), 1, &c, &h32, None), QuoteReading::None);
        assert_eq!(quote_of(&Value::Obj(vec![]), 1, &c, &h32, None), QuoteReading::None);
    }

    #[test]
    fn quote_keys_read_the_four_forms_and_name_each_refusal() {
        let a20 = "0x00000000000000000000000000000000000000aa";
        let t20 = "0x00000000000000000000000000000000000000bb";
        let h32 = "0x1111111111111111111111111111111111111111111111111111111111111111";
        assert_eq!(quote_key(&format!("1:{a20}")), Ok(QuoteKey { chain: 1, item: QuoteItem::Address(a20.into()), token: None }));
        assert_eq!(quote_key(&format!("31337:{h32}:{t20}")), Ok(QuoteKey { chain: 31337, item: QuoteItem::Standard(h32.into()), token: Some(t20.into()) }));
        assert_eq!(quote_key(a20), Err(QuoteKeyError::Parts), "一段");
        assert_eq!(quote_key(&format!("01:{a20}")), Err(QuoteKeyError::Chain), "链号不是整数拼法");
        assert_eq!(quote_key(&format!("1:{}", a20.to_uppercase())), Err(QuoteKeyError::Item), "大写拼法不成键");
        assert_eq!(quote_key(&format!("1:{a20}:{h32}")), Err(QuoteKeyError::Token), "末段另一枚 hex32 在形外");
        assert_eq!(quote_keys_address(1, a20, t20), [format!("1:{a20}:{t20}"), format!("1:{a20}")]);
        assert_eq!(quote_keys_standard(1, h32, t20), [format!("1:{h32}:{t20}"), format!("1:{h32}")]);
    }

    #[test]
    fn the_bare_chain_key_is_a_venue_key_and_quotes_every_venue_on_its_chain() {
        let (a20, h32) = (a(0x11), format!("0x{}", "22".repeat(32)));
        assert_eq!(venue_key("31337"), Ok(VenueKey::Chain(31337)));
        assert_eq!(venue_key(&format!("1:{a20}")), Ok(VenueKey::Item(QuoteKey { chain: 1, item: QuoteItem::Address(a20.clone()), token: None })));
        assert_eq!(venue_key(""), Err(QuoteKeyError::Parts), "空键");
        assert_eq!(venue_key("01"), Err(QuoteKeyError::Chain), "前导零不是整数拼法");
        assert_eq!(venue_key("9007199254740992"), Err(QuoteKeyError::Chain), "超 2^53 − 1");
        let q = |k: &str| Value::Obj(vec![(k.to_string(), Value::Str("0x".into()))]);
        assert!(quotes_venue(&q("1"), 1, &a20, None), "裸键报其链上任一场所");
        assert!(!quotes_venue(&q("1"), 2, &a20, None), "别链不报");
        assert!(quotes_venue(&q(&format!("1:{a20}")), 1, &a20, None));
        assert!(!quotes_venue(&q(&format!("1:{h32}")), 1, &a20, None), "码不知即码键不报");
        assert!(quotes_venue(&q(&format!("1:{h32}:{a20}")), 1, &a(0x33), Some(&h32)));
        assert!(!quotes_venue(&q("01"), 1, &a20, None), "读不成的键不报");
        assert!(!quotes_venue(&Value::Null, 1, &a20, None));
    }

    #[test]
    fn the_narrowing_drops_the_tokenless_key_and_never_guesses_an_unknown_word() {
        let t20 = "0x00000000000000000000000000000000000000bb";
        let h32 = "0x1111111111111111111111111111111111111111111111111111111111111111";
        let item = QuoteItem::Standard(h32.into());
        assert_eq!(quote_keys_of(1, &item, t20, QuoteKeys::Any), vec![format!("1:{h32}:{t20}"), format!("1:{h32}")]);
        assert_eq!(quote_keys_of(1, &item, t20, QuoteKeys::Token), vec![format!("1:{h32}:{t20}")]);
        assert_eq!(QuoteKeys::of(None), Some(QuoteKeys::Any));
        assert_eq!(QuoteKeys::of(Some("TOKEN")), None, "闭集逐字节,大写拼法不成");
    }
}
