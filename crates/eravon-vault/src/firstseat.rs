use crate::roles::Role;
use crate::vfault::{Fault, R};

pub fn of_global(g: &eravon_store::settings::Global, id: &str) -> Option<Role> {
    let (_, seat) = g.first_seats.iter().find(|(i, _)| i.eq_ignore_ascii_case(id))?;
    Role::ALL.into_iter().find(|r| r.as_str() == seat)
}

pub fn of(data: &str, id: &str) -> Result<Option<Role>, eravon_store::fault::Fault> {
    match crate::store::read_global(data) {
        Ok(g) => Ok(of_global(&g, id)),
        Err(eravon_store::fault::Fault::Missing(_)) => Ok(None),
        Err(e) => Err(e),
    }
}

pub fn put(g: &mut eravon_store::settings::Global, id: &str, seat: Role) {
    if of_global(g, id).is_none() {
        g.first_seats.retain(|(i, _)| !i.eq_ignore_ascii_case(id));
        g.first_seats.push((id.to_ascii_lowercase(), seat.as_str().to_string()));
    }
}

pub fn drop_from(g: &mut eravon_store::settings::Global, id: &str) {
    g.first_seats.retain(|(i, _)| !i.eq_ignore_ascii_case(id));
}

pub fn mark(data: &str, address: &str) -> R<()> {
    crate::records::bind(data)?;
    let (row, seat) = crate::records::seat_of(address).map_err(Fault::from)?;
    let mut g = crate::store::global_to_change(data)?;
    if of_global(&g, &row.id).is_some() {
        return Ok(());
    }
    put(&mut g, &row.id, seat);
    crate::store::write_global(data, &g).map_err(Fault::from)
}

pub fn forget(data: &str, id: &str) -> R<()> {
    let mut g = crate::store::global_to_change(data)?;
    if of_global(&g, id).is_none() {
        return Ok(());
    }
    drop_from(&mut g, id);
    crate::store::write_global(data, &g).map_err(Fault::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_seat_is_kept_once_and_read_back_through_the_settings_bytes() {
        let mut g = eravon_store::settings::Global::default();
        put(&mut g, "0xAB", Role::Grantee);
        put(&mut g, "0xab", Role::Author);
        assert_eq!(of_global(&g, "0xab"), Some(Role::Grantee), "victim: a buyer-first identity renamed by a later switch to the seller seat");
        let back = eravon_store::settings::Global::open(&g.seal()).expect("reads back");
        assert_eq!(of_global(&back, "0xAB"), Some(Role::Grantee));
        assert_eq!(of_global(&back, "0xcd"), None, "an identity from before the record has none");
        let mut g = back;
        drop_from(&mut g, "0xab");
        assert_eq!(of_global(&g, "0xab"), None, "a deleted identity imported again starts over");
        assert!(eravon_store::settings::Global::open(&eravon_store::settings::Global::default().seal()).expect("reads").first_seats.is_empty());
    }
}
