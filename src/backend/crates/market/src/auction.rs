//! What a riven auction or direct sale may be posted or saved with.

/// Why the prices of an auction are refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuctionPriceError {
    /// The starting price, or the price of a direct sale, is 0.
    NoPrice { direct: bool },
    /// The buyout is below the starting price.
    BuyoutBelowStart,
    /// A direct sale sells at one price, so its buyout is its price.
    DirectBuyoutDiffers,
}

impl AuctionPriceError {
    /// The message the form shows.
    pub fn message(self) -> &'static str {
        match self {
            AuctionPriceError::NoPrice { direct: true } => {
                "Selling price must be at least 1 platinum."
            }
            AuctionPriceError::NoPrice { direct: false } => {
                "Starting price must be at least 1 platinum."
            }
            AuctionPriceError::BuyoutBelowStart => {
                "Buyout price must be at least the starting price."
            }
            AuctionPriceError::DirectBuyoutDiffers => {
                "A direct sale needs its buyout to equal its price."
            }
        }
    }
}

/// Checks the prices of an auction (`direct` false) or a direct sale before
/// they are sent to warframe.market.
pub fn check_auction_prices(
    starting: u32,
    buyout: Option<u32>,
    direct: bool,
) -> Result<(), AuctionPriceError> {
    if starting == 0 {
        return Err(AuctionPriceError::NoPrice { direct });
    }
    match buyout {
        Some(buyout) if direct && buyout != starting => Err(AuctionPriceError::DirectBuyoutDiffers),
        Some(buyout) if buyout < starting => Err(AuctionPriceError::BuyoutBelowStart),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_auction_needs_a_price_and_a_buyout_not_below_it() {
        assert_eq!(check_auction_prices(100, None, false), Ok(()));
        assert_eq!(check_auction_prices(100, Some(100), false), Ok(()));
        assert_eq!(
            check_auction_prices(100, Some(50), false),
            Err(AuctionPriceError::BuyoutBelowStart)
        );
        assert_eq!(
            check_auction_prices(0, None, false),
            Err(AuctionPriceError::NoPrice { direct: false })
        );
    }

    #[test]
    fn a_direct_sale_sells_at_its_one_price() {
        assert_eq!(check_auction_prices(150, Some(150), true), Ok(()));
        assert_eq!(check_auction_prices(150, None, true), Ok(()));
        assert_eq!(
            check_auction_prices(150, Some(200), true),
            Err(AuctionPriceError::DirectBuyoutDiffers)
        );
        assert_eq!(
            check_auction_prices(0, Some(0), true).map_err(AuctionPriceError::message),
            Err("Selling price must be at least 1 platinum.")
        );
    }
}
