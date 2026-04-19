use serde::{Deserialize, Serialize};

use crate::primitives::{AccountId, Amount, Currency};

/// A balance amount paired with its currency.
///
/// Coinbase returns balance fields as `{value, currency}` objects, not scalars.
/// Preserving the wire shape keeps the per-balance currency reachable — an
/// account's `available_balance.currency` is not guaranteed to match the
/// account's top-level `currency` across all product types.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccountBalance {
    pub value: Amount,
    pub currency: Currency,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Account {
    pub uuid: AccountId,
    pub name: String,
    pub currency: Currency,
    pub available_balance: AccountBalance,
    #[serde(default)]
    pub hold: Option<AccountBalance>,
    #[serde(default)]
    pub default: bool,
    #[serde(default)]
    pub active: bool,
    #[serde(default)]
    pub ready: bool,
}

/// Wire-level response from `GET /api/v3/brokerage/accounts`.
#[derive(Debug, Clone, Deserialize)]
pub struct AccountsResponse {
    pub accounts: Vec<Account>,
    #[serde(default)]
    pub has_next: bool,
    #[serde(default)]
    pub cursor: Option<String>,
    #[serde(default)]
    pub size: Option<i64>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal::Decimal;
    use std::str::FromStr;

    fn dec(s: &str) -> Decimal {
        Decimal::from_str(s).unwrap()
    }

    #[test]
    fn deserialize_account() {
        let json = serde_json::json!({
            "uuid": "acc-123",
            "name": "BTC Wallet",
            "currency": "BTC",
            "available_balance": {"value": "1.5", "currency": "BTC"},
            "hold": {"value": "0.1", "currency": "BTC"},
            "default": true,
            "active": true,
            "ready": true
        });
        let account: Account = serde_json::from_value(json).unwrap();
        assert_eq!(account.uuid.as_str(), "acc-123");
        assert_eq!(account.currency.as_str(), "BTC");
        assert_eq!(account.available_balance.value, Amount::from(dec("1.5")));
        assert_eq!(account.available_balance.currency.as_str(), "BTC");
        let hold = account.hold.expect("hold present");
        assert_eq!(hold.value, Amount::from(dec("0.1")));
        assert_eq!(hold.currency.as_str(), "BTC");
    }

    #[test]
    fn deserialize_accounts_response() {
        let json = serde_json::json!({
            "accounts": [
                {
                    "uuid": "acc-1",
                    "name": "BTC Wallet",
                    "currency": "BTC",
                    "available_balance": {"value": "1.5", "currency": "BTC"},
                    "hold": {"value": "0.1", "currency": "BTC"}
                },
                {
                    "uuid": "acc-2",
                    "name": "USD Wallet",
                    "currency": "USD",
                    "available_balance": {"value": "10000", "currency": "USD"}
                }
            ],
            "has_next": false,
            "size": 2
        });
        let resp: AccountsResponse = serde_json::from_value(json).unwrap();
        assert_eq!(resp.accounts.len(), 2);
        assert!(!resp.has_next);
        assert_eq!(resp.size, Some(2));
        assert_eq!(resp.accounts[0].currency.as_str(), "BTC");
        assert_eq!(
            resp.accounts[1].available_balance.value,
            Amount::from(dec("10000"))
        );
        assert_eq!(resp.accounts[1].available_balance.currency.as_str(), "USD");
        assert!(resp.accounts[1].hold.is_none());
    }
}
