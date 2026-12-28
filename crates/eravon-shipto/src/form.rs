#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Field {
    Label,
    Country,
    Name,
    Phone,
    Region,
    City,
    District,
    Line1,
    Line2,
    Postcode,
    Customs,
    Note,
}

impl Field {
    pub const ALL: [Field; 12] = [Field::Label, Field::Country, Field::Name, Field::Phone, Field::Region, Field::City, Field::District, Field::Line1, Field::Line2, Field::Postcode, Field::Customs, Field::Note];
    pub const PLACED: [Field; 6] = [Field::Region, Field::City, Field::District, Field::Line1, Field::Line2, Field::Postcode];

    pub fn word(self) -> &'static str {
        match self {
            Field::Label => "label",
            Field::Country => "country",
            Field::Name => "name",
            Field::Phone => "phone",
            Field::Region => "region",
            Field::City => "city",
            Field::District => "district",
            Field::Line1 => "line1",
            Field::Line2 => "line2",
            Field::Postcode => "postcode",
            Field::Customs => "customsId",
            Field::Note => "note",
        }
    }

    pub fn of(word: &str) -> Option<Field> {
        Field::ALL.into_iter().find(|f| f.word() == word)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Label {
    Saved,
    Name,
    Phone,
    Country,
    Line1,
    Line2,
    Note,
    Region,
    Province,
    State,
    IndiaState,
    Prefecture,
    ProvinceCity,
    MunicipalityProvince,
    CityCounty,
    Area,
    Emirate,
    County,
    Judet,
    City,
    CityOnly,
    CityWard,
    CityDistrict,
    CityRegency,
    TownCity,
    Suburb,
    District,
    DistrictHk,
    Parish,
    Township,
    Neighbourhood,
    DistrictId,
    AreaDistrict,
    Postal,
    Zip,
    Postcode,
    Cep,
    Customs,
    ClearanceCode,
    TaxCpf,
}

impl Label {
    pub const ALL: [Label; 40] = [
        Label::Saved,
        Label::Name,
        Label::Phone,
        Label::Country,
        Label::Line1,
        Label::Line2,
        Label::Note,
        Label::Region,
        Label::Province,
        Label::State,
        Label::IndiaState,
        Label::Prefecture,
        Label::ProvinceCity,
        Label::MunicipalityProvince,
        Label::CityCounty,
        Label::Area,
        Label::Emirate,
        Label::County,
        Label::Judet,
        Label::City,
        Label::CityOnly,
        Label::CityWard,
        Label::CityDistrict,
        Label::CityRegency,
        Label::TownCity,
        Label::Suburb,
        Label::District,
        Label::DistrictHk,
        Label::Parish,
        Label::Township,
        Label::Neighbourhood,
        Label::DistrictId,
        Label::AreaDistrict,
        Label::Postal,
        Label::Zip,
        Label::Postcode,
        Label::Cep,
        Label::Customs,
        Label::ClearanceCode,
        Label::TaxCpf,
    ];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Form {
    pub large_first: bool,
    pub fields: &'static [Field],
    pub must: &'static [Field],
    pub named: &'static [(Field, Label)],
    pub zips: &'static [&'static str],
    pub zip_eg: &'static str,
}

impl Form {
    pub fn required(&self, f: Field) -> bool {
        matches!(f, Field::Label | Field::Country | Field::Name | Field::Phone) || self.must.contains(&f)
    }

    pub fn label(&self, f: Field) -> Label {
        self.named.iter().find(|(x, _)| *x == f).map(|(_, l)| *l).unwrap_or(match f {
            Field::Label => Label::Saved,
            Field::Country => Label::Country,
            Field::Name => Label::Name,
            Field::Phone => Label::Phone,
            Field::Region => Label::Region,
            Field::City => Label::City,
            Field::District => Label::District,
            Field::Line1 => Label::Line1,
            Field::Line2 => Label::Line2,
            Field::Postcode => Label::Postal,
            Field::Customs => Label::Customs,
            Field::Note => Label::Note,
        })
    }

    pub fn zip_first(&self) -> bool {
        let at = |f: Field| self.fields.iter().position(|x| *x == f);
        matches!((at(Field::Postcode), at(Field::City)), (Some(z), Some(c)) if z < c)
    }
}

pub fn fits(mask: &str, said: &str) -> bool {
    mask.chars().count() == said.chars().count()
        && mask.chars().zip(said.chars()).all(|(m, c)| match m {
            '9' => c.is_ascii_digit(),
            'A' => c.is_ascii_uppercase(),
            '*' => c.is_ascii_digit() || c.is_ascii_uppercase(),
            m => m == c,
        })
}

use Field::{City as C, Customs as U, District as D, Line1 as L1, Line2 as L2, Postcode as Z, Region as R};

const ANY: Form = Form { large_first: false, fields: &[L1, L2, C, R, Z], must: &[L1, C], named: &[], zips: &[], zip_eg: "" };

const fn small(fields: &'static [Field], must: &'static [Field], named: &'static [(Field, Label)], zips: &'static [&'static str], zip_eg: &'static str) -> Form {
    Form { large_first: false, fields, must, named, zips, zip_eg }
}

const fn large(fields: &'static [Field], must: &'static [Field], named: &'static [(Field, Label)], zips: &'static [&'static str], zip_eg: &'static str) -> Form {
    Form { large_first: true, fields, must, named, zips, zip_eg }
}

pub const RULED: [&str; 59] = [
    "CN", "HK", "MO", "TW", "JP", "KR", "SG", "MY", "TH", "ID", "VN", "PH", "IN", "PK", "BD", "AE", "SA", "QA", "KW", "JO", "MA", "EG", "TR", "IL", "GB", "IE", "DE", "FR", "FI", "ES", "IT", "NL", "BE", "CH", "AT", "DK", "NO", "SE", "GR", "CZ", "PL", "PT", "HU", "RO", "UA", "RU", "US", "CA", "MX", "BR", "AR", "CL", "CO", "PE",
    "AU", "NZ", "ZA", "KE", "NG",
];

pub fn form(country: &str) -> Form {
    const EU: &[Field] = &[L1, L2, Z, C];
    const EU_MUST: &[Field] = &[L1, Z, C];
    match country {
        "CN" => large(&[R, C, D, L1, L2, Z], &[R, C, D, L1], &[(R, Label::Province), (C, Label::CityOnly)], &["999999"], "518057"),
        "HK" => large(&[R, D, L1, L2], &[R, D, L1], &[(R, Label::Area), (D, Label::DistrictHk)], &[], ""),
        "MO" => large(&[D, L1, L2], &[L1], &[(D, Label::Parish)], &[], ""),
        "TW" => large(&[R, D, L1, L2, Z], &[R, D, L1, Z], &[(R, Label::CityCounty), (D, Label::Township)], &["999", "99999", "999999"], "106"),
        "JP" => large(&[Z, R, C, L1, L2], &[Z, R, C, L1], &[(R, Label::Prefecture), (C, Label::CityWard)], &["999-9999"], "150-0001"),
        "KR" => large(&[R, C, L1, L2, Z], &[R, L1, Z], &[(R, Label::ProvinceCity), (C, Label::CityDistrict), (U, Label::ClearanceCode)], &["99999"], "06236"),
        "SG" => small(&[L1, L2, Z], &[L1, Z], &[], &["999999"], "048616"),
        "MY" => small(&[L1, L2, C, R, Z], &[L1, C, R, Z], &[(R, Label::State)], &["99999"], "50480"),
        "TH" => small(&[L1, L2, D, C, R, Z], &[L1, C, R, Z], &[(R, Label::Province)], &["99999"], "10330"),
        "ID" => small(&[L1, L2, D, C, R, Z], &[L1, C, R, Z], &[(R, Label::Province), (C, Label::CityRegency), (D, Label::DistrictId)], &["99999"], "12190"),
        "VN" => small(&[L1, L2, D, R, Z], &[L1, R], &[(R, Label::MunicipalityProvince)], &[], ""),
        "PH" => small(&[L1, L2, D, C, R, Z], &[L1, C, Z], &[(R, Label::Province)], &["9999"], "1226"),
        "IN" => small(&[L1, L2, C, R, Z], &[L1, C, R, Z], &[(R, Label::IndiaState)], &["999999"], "560001"),
        "PK" => small(&[L1, L2, C, Z], &[L1, C], &[], &["99999"], "75600"),
        "BD" => small(&[L1, L2, C, Z], &[L1, C], &[], &["9999"], "1212"),
        "AE" => small(&[R, D, L1, L2], &[R, L1], &[(R, Label::Emirate), (D, Label::AreaDistrict)], &[], ""),
        "SA" => small(&[L1, L2, D, C, Z], &[L1, C, Z], &[], &["99999", "99999-9999"], "12214"),
        "QA" => small(&[L1, L2, C], &[L1, C], &[], &[], ""),
        "KW" | "JO" | "MA" => small(&[L1, L2, D, C, Z], &[L1, C], &[], &[], ""),
        "EG" => small(&[L1, L2, C, R, Z], &[L1, C, R], &[(R, Label::Province)], &[], ""),
        "TR" => small(&[L1, L2, D, R, Z], &[L1, D, R, Z], &[(R, Label::Province)], &["99999"], "34435"),
        "IL" => small(&[L1, L2, C, Z], &[L1, C], &[], &["9999999"], "6100000"),
        "GB" => small(&[L1, L2, C, Z], &[L1, C, Z], &[(C, Label::TownCity), (Z, Label::Postcode)], &["A9 9AA", "A99 9AA", "AA9 9AA", "AA99 9AA", "A9A 9AA", "AA9A 9AA"], "SW1A 1AA"),
        "IE" => small(&[L1, L2, C, R, Z], &[L1, C], &[(R, Label::County)], &["A99 ****", "A9A ****"], "D02 X285"),
        "DE" => small(EU, EU_MUST, &[], &["99999"], "10999"),
        "FR" => small(EU, EU_MUST, &[], &["99999"], "75011"),
        "FI" => small(EU, EU_MUST, &[], &["99999"], "00100"),
        "ES" => small(&[L1, L2, Z, C, R], EU_MUST, &[(R, Label::Province)], &["99999"], "28013"),
        "IT" => small(&[L1, L2, Z, C, R], EU_MUST, &[(R, Label::Province)], &["99999"], "00184"),
        "NL" => small(EU, EU_MUST, &[], &["9999 AA"], "1012 AB"),
        "BE" => small(EU, EU_MUST, &[], &["9999"], "1000"),
        "CH" => small(EU, EU_MUST, &[], &["9999"], "8001"),
        "AT" => small(EU, EU_MUST, &[], &["9999"], "1010"),
        "DK" => small(EU, EU_MUST, &[], &["9999"], "1050"),
        "NO" => small(EU, EU_MUST, &[], &["9999"], "0150"),
        "SE" => small(EU, EU_MUST, &[], &["999 99"], "111 29"),
        "GR" => small(EU, EU_MUST, &[], &["999 99"], "105 57"),
        "CZ" => small(EU, EU_MUST, &[], &["999 99"], "110 00"),
        "PL" => small(EU, EU_MUST, &[], &["99-999"], "00-001"),
        "PT" => small(EU, EU_MUST, &[], &["9999-999"], "1100-148"),
        "HU" => small(EU, EU_MUST, &[], &["9999"], "1051"),
        "RO" => small(&[L1, L2, Z, C, R], &[L1, Z, C, R], &[(R, Label::Judet)], &["999999"], "010011"),
        "UA" => small(&[L1, L2, C, R, Z], &[L1, C, Z], &[(R, Label::State)], &["99999"], "01001"),
        "RU" => small(&[L1, L2, C, R, Z], &[L1, C, Z], &[(R, Label::State)], &["999999"], "101000"),
        "US" => small(&[L1, L2, C, R, Z], &[L1, C, R, Z], &[(R, Label::State), (Z, Label::Zip)], &["99999", "99999-9999"], "94103"),
        "CA" => small(&[L1, L2, C, R, Z], &[L1, C, R, Z], &[(R, Label::Province)], &["A9A 9A9"], "M5V 2T6"),
        "MX" => small(&[L1, L2, D, C, R, Z], &[L1, C, R, Z], &[(R, Label::State), (D, Label::Neighbourhood)], &["99999"], "06600"),
        "BR" => small(&[L1, L2, D, C, R, Z], &[L1, C, R, Z], &[(R, Label::State), (D, Label::Neighbourhood), (Z, Label::Cep), (U, Label::TaxCpf)], &["99999-999"], "01310-100"),
        "AR" | "CL" | "CO" | "PE" => small(&[L1, L2, C, R, Z], &[L1, C], &[], &[], ""),
        "AU" => small(&[L1, L2, C, R, Z], &[L1, C, R, Z], &[(R, Label::State), (C, Label::Suburb), (Z, Label::Postcode)], &["9999"], "2000"),
        "NZ" => small(&[L1, L2, D, C, Z], &[L1, C, Z], &[], &["9999"], "6011"),
        "ZA" => small(&[L1, L2, D, C, Z], &[L1, C, Z], &[], &["9999"], "8001"),
        "KE" => small(&[L1, L2, C, Z], &[L1, C], &[], &["99999"], "00100"),
        "NG" => small(&[L1, L2, C, R, Z], &[L1, C], &[(R, Label::State)], &["999999"], "101001"),
        _ => ANY,
    }
}
