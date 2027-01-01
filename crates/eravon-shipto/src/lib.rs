#![forbid(unsafe_code)]

pub mod auto;
pub mod book;
pub mod form;
pub mod letter;
pub mod places;

pub use form::{form, Field, Form, Label};
pub use letter::{latest, read, write, Sent, Words};
pub use places::Tongue;

pub const TEXT_MAX: usize = 200;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Address {
    pub label: String,
    pub name: String,
    pub country: String,
    pub dial: String,
    pub phone: String,
    pub whole: bool,
    pub region: String,
    pub city: String,
    pub district: String,
    pub line1: String,
    pub line2: String,
    pub postcode: String,
    pub customs: String,
    pub note: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fault {
    Missing,
    Form(&'static str),
    Phone,
    Long,
    Country,
    Region,
    Absent,
}

impl Fault {
    pub fn said(&self) -> String {
        match self {
            Fault::Missing => "required".into(),
            Fault::Form(eg) => format!("use the form {eg}"),
            Fault::Phone => "not a valid number: digits, spaces, hyphens and brackets; at least 4 digits, at most 15 with the country code".into(),
            Fault::Long => format!("longer than {TEXT_MAX} characters"),
            Fault::Country => "not in the table; give the two-letter code".into(),
            Fault::Region => "not one of this country's regions".into(),
            Fault::Absent => "this country's addresses have no such field".into(),
        }
    }
}

pub fn clean(s: &str) -> String {
    let spaced: String = s.chars().map(|c| if c.is_control() || matches!(c, '\u{2028}' | '\u{2029}') { ' ' } else { c }).collect();
    spaced.trim().to_string()
}

fn digits(s: &str) -> usize {
    s.bytes().filter(u8::is_ascii_digit).count()
}

fn phone_ok(dial: &str, phone: &str) -> bool {
    let n = digits(phone);
    n >= 4 && dial.len() + n <= 15 && phone.chars().all(|c| c.is_ascii_digit() || matches!(c, ' ' | '-' | '(' | ')'))
}

impl Address {
    pub fn blank(country: &str) -> Address {
        let country = country.to_ascii_uppercase();
        Address { dial: places::dial(&country).unwrap_or_default().to_string(), country, ..Address::default() }
    }

    pub fn get(&self, f: Field) -> &str {
        match f {
            Field::Label => &self.label,
            Field::Name => &self.name,
            Field::Country => &self.country,
            Field::Phone => &self.phone,
            Field::Region => &self.region,
            Field::City => &self.city,
            Field::District => &self.district,
            Field::Line1 => &self.line1,
            Field::Line2 => &self.line2,
            Field::Postcode => &self.postcode,
            Field::Customs => &self.customs,
            Field::Note => &self.note,
        }
    }

    pub fn slot(&mut self, f: Field) -> &mut String {
        match f {
            Field::Label => &mut self.label,
            Field::Name => &mut self.name,
            Field::Country => &mut self.country,
            Field::Phone => &mut self.phone,
            Field::Region => &mut self.region,
            Field::City => &mut self.city,
            Field::District => &mut self.district,
            Field::Line1 => &mut self.line1,
            Field::Line2 => &mut self.line2,
            Field::Postcode => &mut self.postcode,
            Field::Customs => &mut self.customs,
            Field::Note => &mut self.note,
        }
    }

    pub fn move_to(&mut self, country: &str) {
        let country = country.to_ascii_uppercase();
        if country == self.country {
            return;
        }
        if !self.dial_is_its_own() {
            self.dial = places::dial(&country).unwrap_or_default().to_string();
        }
        self.country = country;
        for f in [Field::Region, Field::City, Field::District, Field::Postcode] {
            self.slot(f).clear();
        }
    }

    fn dial_is_its_own(&self) -> bool {
        !self.dial.is_empty() && !self.phone.trim().is_empty() && (self.whole || places::dial(&self.country) != Some(self.dial.as_str()))
    }

    pub fn typed(&mut self, raw: &str) {
        let digits: String = raw.chars().filter(char::is_ascii_digit).collect();
        let whole = raw.trim_start().starts_with('+') && places::dial_of(&digits).is_some_and(|d| digits.len() > d.len() + 2);
        if whole {
            self.call(raw);
        } else {
            self.whole &= !raw.trim().is_empty();
            self.phone = raw.to_string();
        }
    }

    pub fn call(&mut self, raw: &str) {
        let raw = clean(raw);
        let Some(rest) = raw.strip_prefix('+') else {
            self.phone = raw;
            return;
        };
        let bare: String = rest.chars().filter(char::is_ascii_digit).collect();
        let own = Some(self.dial.clone()).filter(|d| !d.is_empty() && bare.starts_with(d.as_str()));
        let Some(dial) = own.or_else(|| places::dial_of(&bare)) else {
            self.phone = raw;
            return;
        };
        let mut left = dial.len();
        let local: String = rest.chars().skip_while(|c| if left == 0 { false } else { left -= usize::from(c.is_ascii_digit()); true }).collect();
        self.phone = local.trim_start_matches([' ', '-', ')']).to_string();
        self.dial = dial;
        self.whole = true;
    }

    pub fn tidy(mut self) -> Address {
        for f in Field::ALL {
            let v = clean(self.get(f));
            *self.slot(f) = v;
        }
        self.country = self.country.to_ascii_uppercase();
        let form = form(&self.country);
        for f in [Field::Region, Field::City, Field::District, Field::Line2, Field::Postcode] {
            if !form.fields.contains(&f) {
                self.slot(f).clear();
            }
        }
        if !form.zips.is_empty() {
            self.postcode = self.postcode.to_uppercase();
        }
        if let Some(whole) = places::region(&self.country, &self.region) {
            self.region = whole.to_string();
        }
        self
    }

    pub fn faults(&self) -> Vec<(Field, Fault)> {
        if places::dial(&self.country).is_none() {
            return vec![(Field::Country, Fault::Country)];
        }
        let form = form(&self.country);
        let mut out = Vec::new();
        for f in Field::ALL {
            let v = self.get(f);
            let shown = !Field::PLACED.contains(&f) || form.fields.contains(&f);
            if v.trim().is_empty() {
                if shown && form.required(f) {
                    out.push((f, Fault::Missing));
                }
                continue;
            }
            if v.chars().count() > TEXT_MAX {
                out.push((f, Fault::Long));
                continue;
            }
            match f {
                Field::Phone if !phone_ok(&self.dial, v) => out.push((f, Fault::Phone)),
                Field::Postcode if !form.zips.is_empty() && !form.zips.iter().any(|z| form::fits(z, v)) => out.push((f, Fault::Form(form.zip_eg))),
                Field::Region if shown && !places::regions(&self.country).is_empty() && places::region(&self.country, v).is_none() => out.push((f, Fault::Region)),
                _ => {}
            }
        }
        out
    }

    pub fn absent(&self, f: Field) -> bool {
        matches!(f, Field::Region | Field::City | Field::District | Field::Line2 | Field::Postcode) && !form(&self.country).fields.contains(&f)
    }

    pub fn whole_phone(&self) -> String {
        if self.dial.is_empty() { self.phone.clone() } else { format!("+{} {}", self.dial, self.phone) }
    }

    pub fn phone_masked(&self) -> String {
        let all: Vec<char> = self.phone.chars().filter(char::is_ascii_digit).collect();
        let tail: String = if all.len() > 7 { all[all.len() - 4..].iter().collect() } else { String::new() };
        format!("+{} ••••{tail}", self.dial)
    }

    pub fn town(&self, t: Tongue) -> String {
        town(&self.country, &self.region, &self.city, &self.district, t)
    }
}

pub fn town(country: &str, region: &str, city: &str, district: &str, t: Tongue) -> String {
    let name = places::name(country, t).unwrap_or(country);
    let near = if country == "CN" && !city.is_empty() { format!("{city}{district}") } else { [city, places::local(region), district].into_iter().find(|x| !x.is_empty()).unwrap_or_default().to_string() };
    if near.is_empty() { name.to_string() } else { format!("{near} · {name}") }
}

pub fn same_label(a: &str, b: &str) -> bool {
    a.trim().to_lowercase() == b.trim().to_lowercase()
}
