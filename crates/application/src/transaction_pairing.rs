use std::collections::BTreeMap;

use crate::PostedTransaction;

pub(crate) fn merge_into_recorded(
    recorded: &[PostedTransaction],
    incoming: &[PostedTransaction],
) -> Option<Vec<PostedTransaction>> {
    let mut pairs: Vec<(usize, &PostedTransaction)> = pair_transactions(recorded, incoming)?
        .into_iter()
        .filter_map(|(incoming_position, recorded_position)| {
            Some((recorded_position, incoming.get(incoming_position)?))
        })
        .collect();
    pairs.sort_by_key(|(position, _)| *position);
    let is_complete = pairs.len() == recorded.len() && pairs.len() == incoming.len();
    is_complete
        .then_some(pairs)?
        .into_iter()
        .zip(recorded)
        .map(|((_, incoming), recorded)| merge(recorded, incoming))
        .collect()
}

fn merge(recorded: &PostedTransaction, incoming: &PostedTransaction) -> Option<PostedTransaction> {
    let is_another_transaction = matches!(
        (&recorded.bank_id, &incoming.bank_id),
        (Some(recorded), Some(incoming)) if recorded != incoming
    );
    (!is_another_transaction).then(|| PostedTransaction {
        transacted: incoming.transacted.or(recorded.transacted),
        kind: incoming.kind.or(recorded.kind),
        category: incoming.category.clone().or(recorded.category.clone()),
        foreign: incoming.foreign.clone().or(recorded.foreign.clone()),
        bank_id: incoming.bank_id.clone().or(recorded.bank_id.clone()),
        ..incoming.clone()
    })
}

fn pair_transactions(
    recorded: &[PostedTransaction],
    incoming: &[PostedTransaction],
) -> Option<BTreeMap<usize, usize>> {
    let mut pairing = Pairing {
        recorded: recorded.iter().map(Some).collect(),
        incoming: incoming.iter().map(Some).collect(),
        recorded_position_of: BTreeMap::new(),
    };
    let same_bank_id = pairing.unique_pairs(|transaction| transaction.bank_id.clone());
    pairing.pair_matching(|recorded, incoming| recorded == incoming);
    pairing.pair_matching(differs_only_in_details);
    if same_bank_id.iter().any(|pair| pairing.has_moved(*pair)) {
        return None;
    }
    pairing.pair_all(same_bank_id);
    let same_day_and_amount =
        pairing.unique_pairs(|transaction| Some((transaction.posted, transaction.amount.cents())));
    pairing.pair_all(same_day_and_amount);
    Some(pairing.recorded_position_of)
}

fn differs_only_in_details(one: &PostedTransaction, other: &PostedTransaction) -> bool {
    let PostedTransaction {
        posted,
        transacted,
        kind: _,
        amount,
        description,
        category: _,
        foreign: _,
        bank_id,
    } = one;
    *posted == other.posted
        && *transacted == other.transacted
        && *amount == other.amount
        && *description == other.description
        && *bank_id == other.bank_id
}

fn resemblance(one: &PostedTransaction, other: &PostedTransaction) -> usize {
    [
        one.posted == other.posted,
        one.amount == other.amount,
        one.description == other.description,
    ]
    .into_iter()
    .filter(|is_same| *is_same)
    .count()
}

struct Pairing<'a> {
    recorded: Vec<Option<&'a PostedTransaction>>,
    incoming: Vec<Option<&'a PostedTransaction>>,
    recorded_position_of: BTreeMap<usize, usize>,
}

impl Pairing<'_> {
    fn unique_pairs<K: Ord>(
        &self,
        key: impl Fn(&PostedTransaction) -> Option<K>,
    ) -> Vec<(usize, usize)> {
        let recorded = unique_positions(&self.recorded, &key);
        unique_positions(&self.incoming, &key)
            .into_iter()
            .filter_map(|(key, incoming)| Some((*recorded.get(&key)?, incoming)))
            .collect()
    }

    fn has_moved(&self, (recorded, incoming): (usize, usize)) -> bool {
        let recorded = self.recorded.get(recorded).copied().flatten();
        let incoming = self.incoming.get(incoming).copied().flatten();
        recorded.zip(incoming).is_some_and(|(recorded, incoming)| {
            let alike = resemblance(recorded, incoming);
            let mut unpaired = self.recorded.iter().flatten();
            alike == 0 || unpaired.any(|other| resemblance(other, incoming) > alike)
        })
    }

    fn pair_all(&mut self, pairs: Vec<(usize, usize)>) {
        for (recorded, incoming) in pairs {
            self.pair(recorded, incoming);
        }
    }

    fn pair_matching(&mut self, is_match: fn(&PostedTransaction, &PostedTransaction) -> bool) {
        for incoming in 0..self.incoming.len() {
            let Some(Some(transaction)) = self.incoming.get(incoming).copied() else {
                continue;
            };
            let matching = self
                .recorded
                .iter()
                .position(|recorded| recorded.is_some_and(|other| is_match(other, transaction)));
            if let Some(recorded) = matching {
                self.pair(recorded, incoming);
            }
        }
    }

    fn pair(&mut self, recorded: usize, incoming: usize) {
        for (side, position) in [
            (&mut self.recorded, recorded),
            (&mut self.incoming, incoming),
        ] {
            if let Some(transaction) = side.get_mut(position) {
                *transaction = None;
            }
        }
        self.recorded_position_of.insert(incoming, recorded);
    }
}

fn unique_positions<K: Ord>(
    transactions: &[Option<&PostedTransaction>],
    key: &impl Fn(&PostedTransaction) -> Option<K>,
) -> BTreeMap<K, usize> {
    let mut positions: BTreeMap<K, Vec<usize>> = BTreeMap::new();
    for (position, transaction) in transactions.iter().enumerate() {
        if let Some(key) = transaction.and_then(key) {
            positions.entry(key).or_default().push(position);
        }
    }
    positions
        .into_iter()
        .filter_map(|(key, positions)| match positions.as_slice() {
            [position] => Some((key, *position)),
            _ => None,
        })
        .collect()
}
