use chrono::Local;

use crate::models::{NewCategory, NewEvent, SellTicketForm, PAYMENT_METHODS};

pub fn current_timestamp() -> String {
    Local::now().format("%Y-%m-%d %H:%M:%S").to_string()
}

pub fn current_date_code() -> String {
    Local::now().format("%Y%m%d").to_string()
}

pub fn format_ticket_code(sequence: u32) -> String {
    format!("EVT-{}-{sequence:04}", current_date_code())
}

pub fn normalize_optional(value: &str) -> Option<String> {
    let trimmed = value.trim();

    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

pub fn parse_price(value: &str) -> Result<f64, String> {
    value
        .trim()
        .parse::<f64>()
        .map_err(|_| "Price must be a valid number.".to_string())
        .and_then(|price| {
            if price < 0.0 {
                Err("Price cannot be negative.".to_string())
            } else {
                Ok(price)
            }
        })
}

pub fn parse_quantity(value: &str) -> Result<i64, String> {
    value
        .trim()
        .parse::<i64>()
        .map_err(|_| "Quantity limit must be a whole number.".to_string())
        .and_then(|quantity| {
            if quantity <= 0 {
                Err("Quantity limit must be greater than zero.".to_string())
            } else {
                Ok(quantity)
            }
        })
}

pub fn validate_event(form: &NewEvent) -> Vec<String> {
    let mut errors = Vec::new();

    if form.name.trim().is_empty() {
        errors.push("Event name is required.".to_string());
    }
    if form.location.trim().is_empty() {
        errors.push("Location is required.".to_string());
    }
    if form.event_date.trim().is_empty() {
        errors.push("Event date is required.".to_string());
    }
    if form.start_time.trim().is_empty() {
        errors.push("Start time is required.".to_string());
    }
    if form.end_time.trim().is_empty() {
        errors.push("End time is required.".to_string());
    }
    if form.description.trim().is_empty() {
        errors.push("Description is required.".to_string());
    }

    errors
}

pub fn validate_category(form: &NewCategory) -> Vec<String> {
    let mut errors = Vec::new();

    if form.event_id <= 0 {
        errors.push("Please choose an event.".to_string());
    }
    if form.name.trim().is_empty() {
        errors.push("Category name is required.".to_string());
    }
    if let Err(error) = parse_price(&form.price) {
        errors.push(error);
    }
    if let Err(error) = parse_quantity(&form.quantity_limit) {
        errors.push(error);
    }

    errors
}

pub fn validate_sell_ticket(form: &SellTicketForm) -> Vec<String> {
    let mut errors = Vec::new();

    if form.event_id <= 0 {
        errors.push("Please choose an event.".to_string());
    }
    if form.category_id <= 0 {
        errors.push("Please choose a ticket category.".to_string());
    }
    if form.customer_name.trim().is_empty() {
        errors.push("Customer name is required.".to_string());
    }
    if !PAYMENT_METHODS.contains(&form.payment_method.trim()) {
        errors.push("Please choose a valid payment method.".to_string());
    }
    if form.sold_by.trim().is_empty() {
        errors.push("Sold by is required.".to_string());
    }

    errors
}

pub fn validate_scan_fields(ticket_code: &str, checked_in_by: &str, gate_name: &str) -> Vec<String> {
    let mut errors = Vec::new();

    if ticket_code.trim().is_empty() {
        errors.push("Ticket code is required.".to_string());
    }
    if checked_in_by.trim().is_empty() {
        errors.push("Checked-in by is required.".to_string());
    }
    if gate_name.trim().is_empty() {
        errors.push("Gate name is required.".to_string());
    }

    errors
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{NewCategory, NewEvent, SellTicketForm};

    #[test]
    fn ticket_code_is_readable() {
        let code = format_ticket_code(8);
        assert!(code.starts_with("EVT-"));
        assert!(code.ends_with("-0008"));
    }

    #[test]
    fn parse_price_rejects_negative_values() {
        assert!(parse_price("-1").is_err());
    }

    #[test]
    fn parse_quantity_requires_positive_integer() {
        assert!(parse_quantity("0").is_err());
        assert_eq!(parse_quantity("25").unwrap(), 25);
    }

    #[test]
    fn event_validation_requires_fields() {
        let errors = validate_event(&NewEvent::default());
        assert_eq!(errors.len(), 6);
    }

    #[test]
    fn category_validation_checks_numeric_fields() {
        let form = NewCategory {
            event_id: 0,
            name: String::new(),
            price: "abc".to_string(),
            quantity_limit: "-4".to_string(),
        };

        assert_eq!(validate_category(&form).len(), 4);
    }

    #[test]
    fn sell_validation_accepts_valid_input() {
        let form = SellTicketForm {
            event_id: 1,
            category_id: 2,
            customer_name: "Alex Student".to_string(),
            customer_phone: String::new(),
            customer_email: String::new(),
            payment_method: "Cash".to_string(),
            sold_by: "Admin".to_string(),
        };

        assert!(validate_sell_ticket(&form).is_empty());
    }
}
