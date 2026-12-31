use crate::{
    hits::{HitSearchFilter, HitSearchPack, HitSearchQuery, SortBy, SortDirection},
    responses::PaginatedResponse,
};
use hitster_core::{Hit, HitId, HitsterData, Pack, normalize_text};
use rocket::tokio::sync::broadcast::Sender;
use std::{cmp::Ordering, collections::HashSet};
use uuid::Uuid;

fn includes_filter(filters: &Option<Vec<HitSearchFilter>>, filter: HitSearchFilter) -> bool {
    filters
        .as_ref()
        .map(|f| f.contains(&filter))
        .unwrap_or(false)
}

pub struct HitService {
    hitster_data: HitsterData,
    /// amount of hits that are currently downloading
    downloading: usize,
    /// amount of hits that are currently processing or waiting for it
    processing: usize,
    /// whether downloads are paused since YouTube blocks this server
    paused: bool,
    dl_sender: Option<Sender<Hit>>,
    availability_sender: Option<Sender<Hit>>,
}

impl HitService {
    pub fn new(hitster_data: HitsterData) -> Self {
        Self {
            hitster_data,
            downloading: 0,
            processing: 0,
            paused: false,
            dl_sender: None,
            availability_sender: None,
        }
    }

    pub fn get_hits(&self) -> Vec<&Hit> {
        self.hitster_data.get_hits()
    }

    pub fn copy_hits(&self) -> Vec<Hit> {
        self.hitster_data
            .get_hits()
            .into_iter()
            .cloned()
            .collect::<Vec<_>>()
    }

    pub fn insert_hit(&mut self, hit: Hit) {
        self.hitster_data.insert_hit(hit);
    }

    pub fn insert_pack(&mut self, pack: Pack) {
        self.hitster_data.insert_pack(pack);
    }

    /// amount of hits that are downloading or waiting to be downloaded
    pub fn downloading(&self) -> usize {
        self.downloading + self.dl_sender.as_ref().map(|d| d.len()).unwrap_or(0)
    }

    pub fn start_download(&mut self) {
        self.downloading += 1;
    }

    /// successfully downloaded hits need to be processed afterwards
    pub fn finish_download(&mut self, success: bool) {
        self.downloading -= 1;

        if success {
            self.processing += 1;
        }
    }

    pub fn processing(&self) -> usize {
        self.processing
    }

    pub fn finish_processing(&mut self) {
        self.processing -= 1;
    }

    pub fn paused(&self) -> bool {
        self.paused
    }

    pub fn set_paused(&mut self, paused: bool) {
        self.paused = paused;
    }

    pub fn get_packs(&self) -> Vec<&Pack> {
        self.hitster_data.get_packs()
    }

    pub fn get_pack(&self, pack: Uuid) -> Option<&Pack> {
        self.hitster_data.get_pack(pack)
    }

    pub fn remove_pack(&mut self, pack: Uuid) -> bool {
        self.hitster_data.remove_pack(pack)
    }

    pub fn get_hits_for_packs(&self, packs: &[Uuid]) -> Vec<&Hit> {
        self.hitster_data.get_hits_for_packs(packs)
    }

    pub fn set_download_sender(&mut self, dl_sender: Sender<Hit>) {
        self.dl_sender = Some(dl_sender);
    }

    pub fn set_availability_sender(&mut self, availability_sender: Sender<Hit>) {
        self.availability_sender = Some(availability_sender);
    }

    pub fn get_hit(&self, hit_id: &HitId) -> Option<&Hit> {
        self.hitster_data.get_hit(hit_id)
    }

    pub fn remove_hit(&mut self, hit: &HitId) -> bool {
        self.hitster_data.remove_hit(hit)
    }

    pub fn search_hits(
        &self,
        query: &HitSearchQuery,
        hits_with_issues: Option<&HashSet<Uuid>>,
    ) -> PaginatedResponse<Hit> {
        let def = HitSearchQuery::default();
        let start = query.start.or(def.start).unwrap();
        let mut amount = query.amount.or(def.amount).unwrap();
        let q = query.query.as_ref().or(def.query.as_ref()).unwrap();
        let mut sort_by = query
            .sort_by
            .as_ref()
            .or(def.sort_by.as_ref())
            .cloned()
            .unwrap();

        if sort_by.is_empty() {
            sort_by.push(SortBy::Title);
        }

        let mut hits = if !q.is_empty() {
            self.hitster_data.search_hits(q)
        } else {
            self.get_hits()
        };

        if let Some(packs) = query.packs.as_ref() {
            let packs = packs
                .iter()
                .filter_map(|pack| match pack {
                    HitSearchPack::Unpacked => None,
                    HitSearchPack::Pack(pack_id) => Some(*pack_id),
                })
                .collect::<Vec<_>>();

            if packs.is_empty() {
                hits.retain(|hit| hit.packs.is_empty());
            } else {
                hits.retain(|hit| packs.iter().any(|pack| hit.packs.contains(pack)));
            }
        }

        if includes_filter(&query.filters, HitSearchFilter::HasIssues)
            && let Some(hits_with_issues) = hits_with_issues
        {
            hits.retain(|hit| hits_with_issues.contains(&hit.id));
        }

        retain_containing(&mut hits, query.title.as_deref(), |hit| &hit.title);
        retain_containing(&mut hits, query.artist.as_deref(), |hit| &hit.artist);
        retain_containing(&mut hits, query.belongs_to.as_deref(), |hit| {
            &hit.belongs_to
        });

        if let Some(year) = query.year_from {
            hits.retain(|hit| hit.year >= year);
        }

        if let Some(year) = query.year_to {
            hits.retain(|hit| hit.year <= year);
        }

        let total = hits.len();

        hits.sort_by(|a, b| {
            let mut res = Ordering::Equal;

            for s in sort_by.iter() {
                res = match s {
                    SortBy::Title => natord::compare_ignore_case(&a.title, &b.title),
                    SortBy::Artist => natord::compare_ignore_case(&a.artist, &b.artist),
                    SortBy::BelongsTo => natord::compare_ignore_case(&a.belongs_to, &b.belongs_to),
                    SortBy::Year => a.year.cmp(&b.year),
                };
                if res != Ordering::Equal {
                    break;
                }
            }
            res
        });

        if query.sort_direction.or(def.sort_direction).unwrap() == SortDirection::Descending {
            hits.reverse();
        }

        let results = hits
            .into_iter()
            .skip(start - 1)
            .take(amount)
            .cloned()
            .collect::<Vec<_>>();

        amount = results.len();

        PaginatedResponse {
            results,
            start,
            end: start + amount - 1,
            total,
        }
    }

    pub fn download_hit(&self, hit: Hit) {
        let _ = self.dl_sender.as_ref().unwrap().send(hit);
    }

    pub fn queue_availability_check(&self, hit: Hit) {
        if let Some(sender) = &self.availability_sender {
            let _ = sender.send(hit);
        }
    }
}

impl Default for HitService {
    fn default() -> Self {
        HitService::new(HitsterData::new(vec![], vec![]))
    }
}

/// only keep hits whose field contains the text, ignoring case and accents
fn retain_containing(hits: &mut Vec<&Hit>, text: Option<&str>, field: impl Fn(&Hit) -> &str) {
    let text = normalize_text(text.unwrap_or_default().trim());

    if !text.is_empty() {
        hits.retain(|hit| normalize_text(field(hit)).contains(&text));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hits::get_hitster_data;

    fn search(query: HitSearchQuery) -> PaginatedResponse<Hit> {
        HitService::new(get_hitster_data().clone()).search_hits(
            &HitSearchQuery {
                amount: Some(usize::MAX),
                ..query
            },
            None,
        )
    }

    #[test]
    fn filters_columns_ignoring_case_and_accents() {
        let res = search(HitSearchQuery {
            artist: Some(" beyonce ".into()),
            packs: None,
            ..Default::default()
        });

        assert!(!res.results.is_empty());
        assert!(res.results.iter().all(|h| h.artist.contains("Beyoncé")));
    }

    #[test]
    fn combines_column_filters() {
        let res = search(HitSearchQuery {
            title: Some("love".into()),
            year_from: Some(1980),
            year_to: Some(1989),
            packs: None,
            ..Default::default()
        });

        assert!(!res.results.is_empty());
        assert_eq!(res.total, res.results.len());
        assert!(res.results.iter().all(|h| {
            (1980..=1989).contains(&h.year) && h.title.to_lowercase().contains("love")
        }));
    }

    #[test]
    fn finds_hits_in_any_of_the_selected_packs() {
        let data = get_hitster_data();
        let packs = data
            .get_packs()
            .iter()
            .take(2)
            .map(|p| p.id)
            .collect::<Vec<_>>();
        let res = search(HitSearchQuery {
            packs: Some(packs.iter().copied().map(HitSearchPack::Pack).collect()),
            ..Default::default()
        });

        assert_eq!(res.total, data.get_hits_for_packs(&packs).len());
    }
}
