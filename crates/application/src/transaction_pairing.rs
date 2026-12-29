use std::collections::BTreeMap;

use crate::PostedTransaction;

pub(crate) fn merge_into_recorded(
    recorded: &[PostedTransaction],
    incoming: &[PostedTransaction],
) -> Option<Vec<PostedTransaction>> {
    let mut pairs: Vec<(usize, &PostedTransaction)> = pair_transactions(recorded, incoming)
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
        bank_id: incoming.bank_id.clone().or(recorded.bank_id.clone()),
        ..incoming.clone()
    })
}

fn pair_transactions(
    recorded: &[PostedTransaction],
    incoming: &[PostedTransaction],
) -> BTreeMap<usize, usize> {
    let mut pairing = Pairing {
        recorded: recorded.iter().map(Some).collect(),
        incoming: incoming.iter().map(Some).collect(),
        recorded_position_of: BTreeMap::new(),
    };
    pairing.pair_unique(|transaction| transaction.bank_id.clone());
    pairing.pair_equal();
    pairing.pair_unique(|transaction| Some((transaction.posted, transaction.amount.cents())));
    pairing.recorded_position_of
}

struct Pairing<'a> {
    recorded: Vec<Option<&'a PostedTransaction>>,
    incoming: Vec<Option<&'a PostedTransaction>>,
    recorded_position_of: BTreeMap<usize, usize>,
}

impl Pairing<'_> {
    fn pair_unique<K: Ord>(&mut self, key: impl Fn(&PostedTransaction) -> Option<K>) {
        let recorded = unique_positions(&self.recorded, &key);
        for (key, incoming) in unique_positions(&self.incoming, &key) {
            if let Some(recorded) = recorded.get(&key) {
                self.pair(*recorded, incoming);
            }
        }
    }

    fn pair_equal(&mut self) {
        for incoming in 0..self.incoming.len() {
            let Some(Some(transaction)) = self.incoming.get(incoming).copied() else {
                continue;
            };
            let equal = self
                .recorded
                .iter()
                .position(|recorded| *recorded == Some(transaction));
            if let Some(recorded) = equal {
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
