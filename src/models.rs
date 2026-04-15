use serde::Deserialize;

pub const PAYMENT_METHODS: [&str; 4] = ["Cash", "Card", "Transfer", "Complimentary"];

#[derive(Debug, Clone)]
pub struct Event {
    pub id: i64,
    pub name: String,
    pub location: String,
    pub event_date: String,
    pub start_time: String,
    pub end_time: String,
    pub description: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct NewEvent {
    pub name: String,
    pub location: String,
    pub event_date: String,
    pub start_time: String,
    pub end_time: String,
    pub description: String,
}

#[derive(Debug, Clone)]
pub struct TicketCategory {
    pub event_name: String,
    pub name: String,
    pub price: f64,
    pub quantity_limit: i64,
    pub sold_count: i64,
    pub remaining_count: i64,
}

impl TicketCategory {
    pub fn price_display(&self) -> String {
        format!("${:.2}", self.price)
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct NewCategory {
    pub event_id: i64,
    pub name: String,
    pub price: String,
    pub quantity_limit: String,
}

#[derive(Debug, Clone)]
pub struct EventOption {
    pub id: i64,
    pub name: String,
    pub event_date: String,
}

impl EventOption {
    pub fn display_name(&self) -> String {
        format!("{} ({})", self.name, self.event_date)
    }
}

#[derive(Debug, Clone)]
pub struct CategoryOption {
    pub id: i64,
    pub event_id: i64,
    pub event_name: String,
    pub name: String,
    pub price: f64,
    pub quantity_limit: i64,
    pub sold_count: i64,
}

impl CategoryOption {
    pub fn display_name(&self) -> String {
        let remaining = self.quantity_limit - self.sold_count;
        format!("{} - {} (${:.2}, {} left)", self.event_name, self.name, self.price, remaining)
    }
}

#[derive(Debug, Clone)]
pub struct TicketListItem {
    pub id: i64,
    pub ticket_code: String,
    pub event_name: String,
    pub category_name: String,
    pub customer_name: String,
    pub sale_price: f64,
    pub status: String,
    pub sold_at: String,
}

impl TicketListItem {
    pub fn sale_price_display(&self) -> String {
        format!("${:.2}", self.sale_price)
    }

    pub fn status_badge_class(&self) -> &'static str {
        status_badge_class(&self.status)
    }
}

#[derive(Debug, Clone)]
pub struct SaleRecord {
    pub payment_method: String,
    pub sold_by: String,
    pub sold_at: String,
    pub amount: f64,
}

impl SaleRecord {
    pub fn amount_display(&self) -> String {
        format!("${:.2}", self.amount)
    }
}

#[derive(Debug, Clone)]
pub struct CheckinRecord {
    pub checked_in_by: String,
    pub checked_in_at: String,
    pub gate_name: String,
    pub note: Option<String>,
}

#[derive(Debug, Clone)]
pub struct TicketDetail {
    pub ticket_code: String,
    pub event_name: String,
    pub location: String,
    pub event_date: String,
    pub start_time: String,
    pub end_time: String,
    pub category_name: String,
    pub customer_name: String,
    pub customer_phone: Option<String>,
    pub customer_email: Option<String>,
    pub sale_price: f64,
    pub status: String,
    pub qr_data: String,
    pub sold_at: String,
    pub checked_in_at: Option<String>,
    pub sale: Option<SaleRecord>,
    pub checkin: Option<CheckinRecord>,
}

impl TicketDetail {
    pub fn sale_price_display(&self) -> String {
        format!("${:.2}", self.sale_price)
    }

    pub fn status_badge_class(&self) -> &'static str {
        status_badge_class(&self.status)
    }

    pub fn checked_in_display(&self) -> &str {
        self.checked_in_at.as_deref().unwrap_or("Not checked in")
    }

    pub fn phone_display(&self) -> &str {
        self.customer_phone.as_deref().unwrap_or("Not provided")
    }

    pub fn email_display(&self) -> &str {
        self.customer_email.as_deref().unwrap_or("Not provided")
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct SellTicketForm {
    pub event_id: i64,
    pub category_id: i64,
    pub customer_name: String,
    pub customer_phone: String,
    pub customer_email: String,
    pub payment_method: String,
    pub sold_by: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct ScanForm {
    pub ticket_code: String,
    pub checked_in_by: String,
    pub gate_name: String,
    pub note: String,
}

#[derive(Debug, Clone)]
pub struct ScanOutcome {
    pub allowed: bool,
    pub message: String,
    pub ticket: Option<TicketDetail>,
}

#[derive(Debug, Clone)]
pub struct DashboardStats {
    pub total_tickets: i64,
    pub total_sold: i64,
    pub total_checked_in: i64,
    pub total_remaining: i64,
    pub total_revenue: f64,
    pub recent_sales: Vec<TicketListItem>,
    pub recent_checkins: Vec<RecentCheckin>,
}

impl DashboardStats {
    pub fn revenue_display(&self) -> String {
        format!("${:.2}", self.total_revenue)
    }
}

#[derive(Debug, Clone)]
pub struct RecentCheckin {
    pub ticket_code: String,
    pub event_name: String,
    pub customer_name: String,
    pub gate_name: String,
    pub checked_in_at: String,
}

#[derive(Debug, Clone)]
pub struct CountRow {
    pub label: String,
    pub count: i64,
}

#[derive(Debug, Clone)]
pub struct RevenueRow {
    pub label: String,
    pub amount: f64,
}

impl RevenueRow {
    pub fn amount_display(&self) -> String {
        format!("${:.2}", self.amount)
    }
}

#[derive(Debug, Clone)]
pub struct InventoryRow {
    pub label: String,
    pub quantity_limit: i64,
    pub sold: i64,
    pub remaining: i64,
}

#[derive(Debug, Clone)]
pub struct ReportsData {
    pub tickets_by_event: Vec<CountRow>,
    pub tickets_by_category: Vec<CountRow>,
    pub sold_vs_checked_in: Vec<CountRow>,
    pub revenue_by_category: Vec<RevenueRow>,
    pub revenue_by_event: Vec<RevenueRow>,
    pub remaining_by_category: Vec<InventoryRow>,
}

#[derive(Debug, Clone)]
pub struct SellPageData {
    pub events: Vec<EventOption>,
    pub categories: Vec<CategoryOption>,
}

pub fn status_badge_class(status: &str) -> &'static str {
    match status {
        "CheckedIn" => "badge badge-checked-in",
        "Cancelled" => "badge badge-cancelled",
        "Expired" => "badge badge-expired",
        "Available" => "badge badge-available",
        _ => "badge badge-sold",
    }
}
