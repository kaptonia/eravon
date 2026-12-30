use crate::house::i18n::{filln_in, get, Key};
use crate::house::post::ship::{Stand, State};
use eravon_orders::shipto::{Book, Kept};
use eravon_shipto::{places, Address, Fault, Field, Label, Sent, Tongue, Words};

fn t(k: Key) -> String {
    get(crate::lang::tongue().base(), k).0
}

fn filln(k: Key, args: &[&str]) -> String {
    filln_in(crate::lang::tongue().base(), k, args)
}

pub fn tongue() -> Tongue {
    match crate::lang::tongue() {
        crate::lang::Tongue::Zh => Tongue::Zh,
        crate::lang::Tongue::En => Tongue::En,
        crate::lang::Tongue::Es => Tongue::Es,
        crate::lang::Tongue::Ar => Tongue::Ar,
        crate::lang::Tongue::Fr => Tongue::Fr,
        crate::lang::Tongue::Id => Tongue::Id,
    }
}

const fn key_of(l: Label) -> Key {
    match l {
        Label::Saved => Key::BookColName,
        Label::Name => Key::ShipFieldName,
        Label::Phone => Key::ShipFieldPhone,
        Label::Country => Key::ShipFieldCountry,
        Label::Line1 => Key::ShipFieldLine1,
        Label::Line2 => Key::ShipFieldLine2,
        Label::Note => Key::ShipFieldNote,
        Label::Region => Key::ShipRegion,
        Label::Province => Key::ShipRegionProvince,
        Label::State => Key::ShipRegionState,
        Label::IndiaState => Key::ShipRegionIn,
        Label::Prefecture => Key::ShipRegionJp,
        Label::ProvinceCity => Key::ShipRegionKr,
        Label::MunicipalityProvince => Key::ShipRegionVn,
        Label::CityCounty => Key::ShipRegionTw,
        Label::Area => Key::ShipRegionHk,
        Label::Emirate => Key::ShipRegionAe,
        Label::County => Key::ShipRegionIe,
        Label::Judet => Key::ShipRegionRo,
        Label::City => Key::ShipCity,
        Label::CityOnly => Key::ShipCityCn,
        Label::CityWard => Key::ShipCityJp,
        Label::CityDistrict => Key::ShipCityKr,
        Label::CityRegency => Key::ShipCityId,
        Label::TownCity => Key::ShipCityGb,
        Label::Suburb => Key::ShipCityAu,
        Label::District => Key::ShipDistrict,
        Label::DistrictHk => Key::ShipDistrictHk,
        Label::Parish => Key::ShipDistrictMo,
        Label::Township => Key::ShipDistrictTw,
        Label::Neighbourhood => Key::ShipDistrictMx,
        Label::DistrictId => Key::ShipDistrictId,
        Label::AreaDistrict => Key::ShipDistrictAe,
        Label::Postal => Key::ShipZip,
        Label::Zip => Key::ShipZipUs,
        Label::Postcode => Key::ShipZipGb,
        Label::Cep => Key::ShipZipBr,
        Label::Customs => Key::ShipCustoms,
        Label::ClearanceCode => Key::ShipCustomsKr,
        Label::TaxCpf => Key::ShipCustomsBr,
    }
}

fn shown(k: Key) -> Key {
    match (tongue(), k) {
        (Tongue::Zh, Key::ShipZipUs | Key::ShipZipGb | Key::ShipZipBr) => Key::ShipZip,
        (Tongue::Zh, Key::ShipTab) => Key::ShipOne,
        (Tongue::En, Key::ShipCityCn) => Key::ShipCity,
        (Tongue::En, Key::ShipRegionIn) => Key::ShipRegionState,
        (Tongue::En, Key::ShipRegionVn) => Key::ShipRegionKr,
        (Tongue::En, Key::ShipRegionRo) => Key::ShipRegionIe,
        (Tongue::En, Key::ShipDistrictHk | Key::ShipDistrictId) => Key::ShipDistrict,
        (Tongue::Zh | Tongue::En, Key::ShipDistrictAe) => Key::ShipRegionHk,
        _ => k,
    }
}

pub fn label(l: Label) -> String {
    t(shown(key_of(l)))
}

pub fn tab_word() -> String {
    t(shown(Key::ShipTab))
}

pub fn text(a: &Address, again: bool) -> String {
    let head = if again { format!("{}({})", t(Key::ShipOne), t(Key::ShipUpdated)) } else { t(Key::ShipOne) };
    eravon_shipto::write(a, &Words { tongue: tongue(), head, label: &label }, again)
}

pub fn country(code: &str) -> String {
    places::name(code, tongue()).unwrap_or(code).to_string()
}

pub fn town(k: &Kept) -> String {
    k.address.town(tongue())
}

pub fn rows(s: &Sent) -> Vec<(Field, String, String)> {
    s.order().into_iter().map(|f| (f, label(s.label(f)), if f == Field::Country { country(&s.country) } else { s.get(f).to_string() })).collect()
}

pub fn why(f: &Fault) -> String {
    match f {
        Fault::Missing => t(Key::ShipRequired),
        Fault::Form(eg) => filln(Key::ShipForm, &[eg]),
        Fault::Phone => t(Key::ShipBadPhone),
        Fault::Region | Fault::Country => t(Key::ShipPick),
        Fault::Long | Fault::Absent => t(Key::ErrESHIPTOFIELD),
    }
}

pub fn auto_line(b: &Book) -> Option<String> {
    b.auto.then(|| default_label(b).map_or_else(|| t(Key::LedgerUnadded), |l| filln(Key::ShipAutoAt, &[&l])))
}

pub fn at_pay(data: &str, me: &str, pl: &crate::house::paylink::PayLink) -> Option<String> {
    if pl.ship != Some(true) || pl.company_on {
        return None;
    }
    auto_line(&eravon_orders::shipto::book(data, me).ok()?)
}

pub fn default_label(b: &Book) -> Option<String> {
    b.default_one().map(|k| k.address.label.clone())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Form {
    pub was: Option<String>,
    pub address: Address,
    pub default: bool,
    pub held_default: bool,
    pub tried: bool,
    pub said: Option<String>,
    pub for_order: Option<String>,
}

impl Form {
    pub fn fresh(b: Option<&Book>, for_order: Option<String>) -> Form {
        let first = b.is_none_or(|b| b.rows.is_empty());
        let near = b.and_then(Book::default_one).map_or(String::new(), |k| k.address.country.clone());
        Form { was: None, address: Address::blank(&near), default: first, held_default: first, tried: false, said: None, for_order }
    }

    pub fn of(k: &Kept) -> Form {
        Form { was: Some(k.address.label.clone()), address: k.address.clone(), default: k.default, held_default: k.default, tried: false, said: None, for_order: None }
    }

    pub fn why(&self, f: Field) -> Option<String> {
        if !self.tried {
            return None;
        }
        if f == Field::Label
            && let Some(s) = &self.said
        {
            return Some(s.clone());
        }
        self.address.clone().tidy().faults().into_iter().find(|(x, _)| *x == f).map(|(_, e)| why(&e))
    }

    pub fn fields(&self) -> Vec<Field> {
        let form = eravon_shipto::form(&self.address.country);
        [Field::Label, Field::Country, Field::Name, Field::Phone].into_iter().chain(form.fields.iter().copied()).chain([Field::Customs, Field::Note]).collect()
    }

    pub fn args(&self) -> Vec<(String, String)> {
        let a = &self.address;
        let mut v: Vec<(String, String)> = self.fields().into_iter().filter(|f| !matches!(f, Field::Label | Field::Phone)).map(|f| (flag_of(f).to_string(), a.get(f).to_string())).collect();
        v.push(("phone".into(), if a.phone.trim_start().starts_with('+') || a.phone.trim().is_empty() { a.phone.clone() } else { a.whole_phone() }));
        match &self.was {
            Some(w) => v.extend([("label".to_string(), w.clone()), ("new-label".to_string(), a.label.clone())]),
            None => v.push(("label".into(), a.label.clone())),
        }
        v.push(("default".into(), self.default.to_string()));
        v
    }
}

pub fn flag_of(f: Field) -> &'static str {
    match f {
        Field::Customs => "customs-id",
        f => f.word(),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SheetRow {
    pub label: String,
    pub name: String,
    pub town: String,
    pub country: String,
    pub default: bool,
    pub text: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Sheet {
    pub instance: String,
    pub rows: Vec<SheetRow>,
    pub pick: usize,
    pub replaces_at: Option<u64>,
    pub said: Option<String>,
}

impl Sheet {
    pub fn of(data: &str, me: &str, c: &crate::house::post::ops::CaseRef, picked: Option<&str>) -> Result<Sheet, String> {
        let b = eravon_orders::shipto::book(data, me).map_err(|(n, d)| format!("{n}: {d}"))?;
        let before = crate::house::post::ship::last_sent(data, me, c)?;
        let rows: Vec<SheetRow> = b.rows.iter().map(|k| SheetRow { label: k.address.label.clone(), name: k.address.name.clone(), town: town(k), country: k.address.country.clone(), default: k.default, text: text(&k.address, before.is_some()) }).collect();
        let pick = picked.and_then(|l| rows.iter().position(|r| r.label == l)).or_else(|| rows.iter().position(|r| r.default)).unwrap_or(0);
        Ok(Sheet { instance: c.case.venue.to_ascii_lowercase(), rows, pick, replaces_at: before.map(|h| h.at), said: None })
    }

    pub fn picked(&self) -> Option<&SheetRow> {
        self.rows.get(self.pick)
    }
}

pub fn replaces(at: u64) -> String {
    filln(Key::ShipReplaces, &[&crate::house::shown::figure::short_at(at)])
}

pub fn seller_on(sh: &crate::shell::Shell, instance: &str) -> (String, bool, bool) {
    use crate::house::post::rows::{flag, list, text};
    let p = &sh.desk.post;
    let lines = p.lines.as_ref().and_then(|r| r.as_ref().ok()).filter(|l| text(l, "instance").eq_ignore_ascii_case(instance));
    let seller = lines.and_then(|l| list(l, "members").iter().find(|m| text(m, "seat") == "seller"));
    let name = seller.map(|m| Some(text(m, "label")).filter(|l| !l.is_empty()).unwrap_or_else(|| eravon_orders::table::short(&text(m, "address")))).unwrap_or_default();
    (name, seller.is_none_or(|m| text(m, "state") != "none"), lines.is_none_or(|l| flag(l, "judgeAccepted")))
}

#[derive(Default)]
pub struct Ui {
    pub tab: bool,
    pub want: bool,
    pub form: Option<Form>,
    pub delete: Option<String>,
    pub sheet: Option<Sheet>,
    pub said: Option<Result<eravon_literals::json::Out, String>>,
}

pub fn stand_words(s: &Stand) -> String {
    match s.state {
        State::Later => t(Key::ShipAfterAccept),
        State::Auto => crate::fill!(Key::ShipAutoAt; s.label.clone()),
        State::Hold => t(Key::ShipAutoHold),
        State::NotSent => t(Key::ShipNotSent),
        State::Sending => t(Key::MsgSending),
        State::Sent => crate::fill!(Key::ShipSentAt; crate::house::shown::figure::short_at(s.at)),
        State::Elsewhere => t(Key::ShipElsewhere),
        State::Failed => t(Key::MsgNotDelivered),
    }
}
