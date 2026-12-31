use std::sync::Arc;

use loom_domain::{CoverArtId, IdError};

use super::*;

const BUDGET: usize = 6;
const SMALL: &[u8] = b"abc";
const LARGE: &[u8] = b"large";
const OVERSIZED: &[u8] = b"oversized";

#[test]
fn the_encoded_budget_evicts_the_least_recently_used_cover() -> Result<(), IdError> {
    let [first, second, third] = ["first", "second", "third"].map(CoverArtId::try_from);
    let [first, second, third] = [first?, second?, third?].map(SizedCover::standard);
    let mut cache = EncodedCovers::new(BUDGET);
    let first_bytes = Arc::<[u8]>::from(SMALL);
    cache.insert(&first, Arc::clone(&first_bytes));
    cache.insert(&second, Arc::from(SMALL));
    assert!(
        cache
            .get(&first)
            .is_some_and(|cached| Arc::ptr_eq(&cached, &first_bytes)),
        "cache hits share the original encoded allocation"
    );

    cache.insert(&third, Arc::from(SMALL));
    assert_eq!(cache.get(&second), None);
    assert_eq!(cache.get(&first).as_deref(), Some(SMALL));
    assert_eq!(cache.get(&third).as_deref(), Some(SMALL));
    assert_eq!(cache.bytes, BUDGET);
    Ok(())
}

#[test]
fn the_encoded_budget_accounts_for_size_and_skips_oversized_covers() -> Result<(), IdError> {
    let [first, second, third] = ["first", "second", "third"].map(CoverArtId::try_from);
    let [first, second, third] = [first?, second?, third?].map(SizedCover::standard);
    let mut cache = EncodedCovers::new(BUDGET);
    cache.insert(&first, Arc::from(SMALL));
    cache.insert(&second, Arc::from(LARGE));
    cache.insert(&third, Arc::from(OVERSIZED));

    assert_eq!(cache.get(&first), None);
    assert_eq!(cache.get(&second).as_deref(), Some(LARGE));
    assert_eq!(cache.get(&third), None);
    assert_eq!(cache.bytes, LARGE.len());
    Ok(())
}
