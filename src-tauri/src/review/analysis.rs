//! Asking KataGo about the positions of a review.

use super::record::{NodeData, Review, Segment};
use super::{ReviewError, Reviewer};
use crate::session::Event;
use engine::{Engine, Query};
use std::collections::BTreeSet;
use std::time::Duration;

/// How often a running analysis updates the screen.
const UPDATE_EVERY: Duration = Duration::from_millis(150);

impl Reviewer {
    pub(super) fn spawn_analysis(&self, generation: u64, leaf: usize, main: bool) {
        use std::sync::atomic::Ordering;
        let this = self.clone();
        self.queued.fetch_add(1, Ordering::SeqCst);
        tokio::spawn(async move {
            let result = this.analyze(generation, leaf, main).await;
            this.queued.fetch_sub(1, Ordering::SeqCst);
            // Another record took its place: the cancelling was on purpose.
            let current = this.inner.lock().await.by_generation(generation).is_some();
            if let Err(e) = result
                && current
            {
                log::warn!("review analysis failed: {e}");
                this.session.sink().emit(Event::Error {
                    message: format!("Review analysis failed: {e}"),
                });
            }
            // Final state with the updated "running" flag.
            this.emit().await;
        });
    }

    /// Analyses the positions on the path to `leaf` that need it.
    /// Without KataGo it does nothing; `resume` catches up later.
    async fn analyze(&self, generation: u64, leaf: usize, main: bool) -> Result<(), ReviewError> {
        let Ok(engine) = self.session.engine().await else {
            return Ok(());
        };
        let visits = self.session.visits().await;
        let Some(parts) = self
            .inner
            .lock()
            .await
            .by_generation(generation)
            .map(|r| r.segments(leaf).0)
        else {
            return Ok(());
        };
        if main && let Some(r) = self.inner.lock().await.by_generation(generation) {
            r.main_done = 0;
            r.main_total = parts.iter().map(|p| missing(r, p, visits).len()).sum();
        }
        for part in &parts {
            self.analyze_part(&*engine, generation, part, visits, main)
                .await?;
        }
        Ok(())
    }

    /// One query for one part of a line.
    async fn analyze_part(
        &self,
        engine: &dyn Engine,
        generation: u64,
        part: &Segment,
        visits: u32,
        main: bool,
    ) -> Result<(), ReviewError> {
        let (query, revisions) = {
            let mut inner = self.inner.lock().await;
            let Some(r) = inner.by_generation(generation) else {
                return Ok(());
            };
            let turns = missing(r, part, visits);
            // KataGo refuses a position with stones that have no liberties.
            if turns.is_empty() || !part.is_playable() {
                return Ok(());
            }
            r.query_seq += 1;
            let id = format!("r{}-{}", r.generation, r.query_seq);
            let mut q = Query::for_game(id.clone(), &part.game)
                .turns(turns.into_iter().collect())
                .visits(visits);
            q.include_ownership = true;
            r.running.insert(id);
            let revisions: Vec<u32> = part
                .nodes
                .iter()
                .map(|(n, _)| r.data[*n].revision)
                .collect();
            (q, revisions)
        };
        let qid = query.id.clone();
        let mut stream = match engine.analyze(query) {
            Ok(s) => s,
            Err(e) => {
                if let Some(r) = self.inner.lock().await.by_generation(generation) {
                    r.running.remove(&qid);
                }
                return Err(ReviewError::Other(e.to_string()));
            }
        };
        let mut result = Ok(());
        let mut shown = tokio::time::Instant::now();
        while let Some(item) = stream.recv().await {
            let resp = match item {
                Ok(r) if !r.is_during_search => r,
                Ok(_) => continue,
                Err(e) => {
                    result = Err(ReviewError::Other(e.to_string()));
                    break;
                }
            };
            {
                let mut inner = self.inner.lock().await;
                let Some(r) = inner.by_generation(generation) else {
                    return Ok(()); // review replaced
                };
                let mut news = Vec::new();
                for ((n, turn), revision) in part.nodes.iter().zip(&revisions) {
                    let data = &mut r.data[*n];
                    if *turn == resp.turn_number
                        && data.revision == *revision
                        && is_missing(data, visits)
                    {
                        data.analysis = Some(resp.clone());
                        data.visits = visits;
                        news.push(*n);
                    }
                }
                if main {
                    r.main_done += 1;
                }
                inner.tell_analysis(generation, &news);
            }
            // Every update sends the whole record: not for each position.
            if shown.elapsed() >= UPDATE_EVERY {
                self.emit().await;
                shown = tokio::time::Instant::now();
            }
        }
        if let Some(r) = self.inner.lock().await.by_generation(generation) {
            r.running.remove(&qid);
        }
        result
    }
}

/// Not analysed yet, or less closely than the user wants now.
fn is_missing(d: &NodeData, visits: u32) -> bool {
    !d.pending && (d.analysis.is_none() || d.visits < visits)
}

/// Turns of a part that need an analysis.
fn missing(r: &Review, part: &Segment, visits: u32) -> BTreeSet<usize> {
    part.nodes
        .iter()
        .filter(|(n, _)| is_missing(&r.data[*n], visits))
        .map(|(_, turn)| *turn)
        .collect()
}
