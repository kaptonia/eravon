use crate::form::{form, Field, Label};
use crate::places::{self, Tongue};
use crate::{clean, Address};

pub const HEAD: &str = "Shipping address";
pub const HEAD_AGAIN: &str = "Shipping address (updated, use this one)";

pub const KEYS: [(Field, &str); 11] = [
    (Field::Name, "Name"),
    (Field::Phone, "Phone"),
    (Field::Country, "Country"),
    (Field::Region, "State/Province"),
    (Field::City, "City"),
    (Field::District, "District"),
    (Field::Line1, "Address"),
    (Field::Line2, "Address 2"),
    (Field::Postcode, "Postal code"),
    (Field::Customs, "Customs ID"),
    (Field::Note, "Note"),
];

fn key_of(f: Field) -> &'static str {
    KEYS.iter().find(|(x, _)| *x == f).map_or("", |(_, k)| k)
}

pub struct Words<'a> {
    pub tongue: Tongue,
    pub head: String,
    pub label: &'a dyn Fn(Label) -> String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Sent {
    pub name: String,
    pub phone: String,
    pub country: String,
    pub region: String,
    pub city: String,
    pub district: String,
    pub line1: String,
    pub line2: String,
    pub postcode: String,
    pub customs: String,
    pub note: String,
}

impl Sent {
    pub fn of(a: &Address) -> Sent {
        let [name, phone, country, region, city, district, line1, line2, postcode, customs, note] = [&a.name, &a.whole_phone(), &a.country, &a.region, &a.city, &a.district, &a.line1, &a.line2, &a.postcode, &a.customs, &a.note].map(|x| clean(x));
        Sent { name, phone, country, region, city, district, line1, line2, postcode, customs, note }
    }

    pub fn get(&self, f: Field) -> &str {
        match f {
            Field::Label => "",
            Field::Name => &self.name,
            Field::Phone => &self.phone,
            Field::Country => &self.country,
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

    fn slot(&mut self, f: Field) -> Option<&mut String> {
        Some(match f {
            Field::Label => return None,
            Field::Name => &mut self.name,
            Field::Phone => &mut self.phone,
            Field::Country => &mut self.country,
            Field::Region => &mut self.region,
            Field::City => &mut self.city,
            Field::District => &mut self.district,
            Field::Line1 => &mut self.line1,
            Field::Line2 => &mut self.line2,
            Field::Postcode => &mut self.postcode,
            Field::Customs => &mut self.customs,
            Field::Note => &mut self.note,
        })
    }

    pub fn order(&self) -> Vec<Field> {
        let form = form(&self.country);
        let mut out = vec![Field::Name, Field::Phone];
        if form.large_first {
            out.push(Field::Country);
        }
        out.extend(form.fields);
        out.extend(Field::PLACED.into_iter().filter(|f| !form.fields.contains(f)));
        if !form.large_first {
            out.push(Field::Country);
        }
        out.extend([Field::Customs, Field::Note]);
        out.retain(|f| !self.get(*f).is_empty());
        out
    }

    pub fn label(&self, f: Field) -> Label {
        form(&self.country).label(f)
    }

    pub fn town(&self, t: Tongue) -> String {
        crate::town(&self.country, &self.region, &self.city, &self.district, t)
    }

    pub fn block(&self) -> String {
        let form = form(&self.country);
        let on = |sep: &str, v: &[&str]| v.iter().filter(|x| !x.is_empty()).copied().collect::<Vec<_>>().join(sep);
        let who = format!("{} {}", self.name, self.phone);
        let english = places::name(&self.country, Tongue::En).unwrap_or(&self.country);
        let lines = if self.country == "CN" {
            vec![who, on(" ", &[&on("", &[places::local(&self.region), &self.city, &self.district, &self.line1]), &self.line2]), on(" ", &[&self.postcode, places::name("CN", Tongue::Zh).unwrap_or_default()])]
        } else if form.large_first {
            vec![who, on(" ", &[&self.postcode, &self.region, &self.city, &self.district]), on(" ", &[&self.line1, &self.line2]), english.to_string()]
        } else {
            let town = if form.zip_first() { on(", ", &[&on(" ", &[&self.postcode, &self.city]), &self.district, &self.region]) } else { on(" ", &[&on(", ", &[&self.district, &self.city, &self.region]), &self.postcode]) };
            vec![self.name.clone(), self.line1.clone(), self.line2.clone(), town, english.to_string(), self.phone.clone()]
        };
        lines.into_iter().filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n")
    }
}

pub fn write(a: &Address, w: &Words<'_>, again: bool) -> String {
    let s = Sent::of(a);
    let en = w.tongue == Tongue::En;
    let head = if again { HEAD_AGAIN } else { HEAD };
    let mut out = if en || w.head.is_empty() { head.to_string() } else { format!("{} {head}", w.head) };
    for f in s.order() {
        let key = key_of(f);
        let value = if f == Field::Country {
            let (own, english) = (places::name(&s.country, w.tongue).unwrap_or_default(), places::name(&s.country, Tongue::En).unwrap_or_default());
            if own == english { format!("{english} ({})", s.country) } else { format!("{own} {english} ({})", s.country) }
        } else {
            s.get(f).to_string()
        };
        out.push('\n');
        if !en {
            out.push_str(&(w.label)(s.label(f)).replace(['\n', ':'], " "));
            out.push(' ');
        }
        out.push_str(&format!("{key}: {value}"));
    }
    out
}

pub fn read(text: &str) -> Option<Sent> {
    let (head, rest) = text.split_once('\n')?;
    if !head.contains(HEAD) {
        return None;
    }
    let mut s = Sent::default();
    let mut had: Vec<Field> = Vec::new();
    for line in rest.split('\n') {
        let (left, value) = line.split_once(": ")?;
        let (f, _) = KEYS.iter().find(|(_, k)| left.strip_suffix(k).is_some_and(|b| b.is_empty() || b.ends_with(' ')))?;
        if had.contains(f) || value.is_empty() {
            return None;
        }
        had.push(*f);
        *s.slot(*f)? = value.to_string();
    }
    if ![Field::Name, Field::Phone, Field::Country, Field::Line1].iter().all(|f| had.contains(f)) {
        return None;
    }
    let code = s.country.strip_suffix(')').and_then(|c| c.rsplit_once('(')).map(|(_, c)| c.to_string()).filter(|c| places::dial(c).is_some())?;
    s.country = code;
    Some(s)
}

pub fn latest<I: Ord + Clone>(sent: impl IntoIterator<Item = (u64, I)>) -> Option<I> {
    sent.into_iter().max().map(|(_, id)| id)
}
