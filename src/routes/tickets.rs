use askama::Template;
use axum::{
    extract::{Form, Path},
    http::StatusCode,
    response::{IntoResponse, Redirect, Response},
    routing::get,
    Router,
};

use crate::{
    db,
    models::{
        CategoryOption, Event, EventOption, NewCategory, NewEvent, ScanForm, ScanOutcome,
        SellPageData, SellTicketForm, TicketCategory, TicketDetail, TicketListItem, PAYMENT_METHODS,
    },
    routes::render_template,
    utils::{validate_category, validate_event, validate_sell_ticket},
};

pub fn router() -> Router {
    Router::new()
        .route("/events", get(events_page).post(create_event))
        .route("/events/new", get(new_event_page))
        .route("/categories", get(categories_page).post(create_category))
        .route("/categories/new", get(new_category_page))
        .route("/tickets", get(tickets_page))
        .route("/tickets/sell", get(sell_ticket_page).post(sell_ticket))
        .route("/tickets/{id}", get(ticket_detail_page))
        .route("/scan", get(scan_page).post(process_scan))
}

#[derive(Template)]
#[template(path = "events.html")]
struct EventsTemplate {
    page_title: &'static str,
    active_page: &'static str,
    has_events: bool,
    events: Vec<Event>,
}

#[derive(Template)]
#[template(path = "event_new.html")]
struct NewEventTemplate {
    page_title: &'static str,
    active_page: &'static str,
    errors: Vec<String>,
    form: NewEvent,
}

#[derive(Template)]
#[template(path = "categories.html")]
struct CategoriesTemplate {
    page_title: &'static str,
    active_page: &'static str,
    has_categories: bool,
    categories: Vec<TicketCategory>,
}

#[derive(Template)]
#[template(path = "category_new.html")]
struct NewCategoryTemplate {
    page_title: &'static str,
    active_page: &'static str,
    errors: Vec<String>,
    events: Vec<EventOption>,
    has_events: bool,
    form: NewCategory,
}

#[derive(Template)]
#[template(path = "tickets.html")]
struct TicketsTemplate {
    page_title: &'static str,
    active_page: &'static str,
    has_tickets: bool,
    tickets: Vec<TicketListItem>,
}

#[derive(Template)]
#[template(path = "create_ticket.html")]
struct SellTicketTemplate {
    page_title: &'static str,
    active_page: &'static str,
    errors: Vec<String>,
    success_message: String,
    form: SellTicketForm,
    events: Vec<EventOption>,
    categories: Vec<CategoryOption>,
    has_events: bool,
    has_categories: bool,
    payment_methods: Vec<PaymentMethodOption>,
}

#[derive(Clone)]
struct PaymentMethodOption {
    value: String,
    selected: bool,
}

#[derive(Template)]
#[template(path = "ticket_detail.html")]
struct TicketDetailTemplate {
    page_title: String,
    active_page: &'static str,
    has_sale: bool,
    has_checkin: bool,
    ticket: TicketDetail,
}

#[derive(Template)]
#[template(path = "scan.html")]
struct ScanTemplate {
    page_title: &'static str,
    active_page: &'static str,
    errors: Vec<String>,
    outcome_message: String,
    outcome_class: &'static str,
    has_outcome: bool,
    has_ticket: bool,
    form: ScanForm,
    ticket: Option<TicketDetail>,
}

async fn events_page() -> Response {
    match db::list_events() {
        Ok(events) => render_template(&EventsTemplate {
            page_title: "Events",
            active_page: "events",
            has_events: !events.is_empty(),
            events,
        }),
        Err(error) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Failed to load events: {error}"),
        )
            .into_response(),
    }
}

async fn new_event_page() -> Response {
    render_template(&NewEventTemplate {
        page_title: "Create Event",
        active_page: "events",
        errors: Vec::new(),
        form: NewEvent::default(),
    })
}

async fn create_event(Form(form): Form<NewEvent>) -> Response {
    let errors = validate_event(&form);
    if !errors.is_empty() {
        return render_template(&NewEventTemplate {
            page_title: "Create Event",
            active_page: "events",
            errors,
            form,
        });
    }

    match db::create_event(&form) {
        Ok(_) => Redirect::to("/events").into_response(),
        Err(error) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Failed to create event: {error}"),
        )
            .into_response(),
    }
}

async fn categories_page() -> Response {
    match db::list_categories() {
        Ok(categories) => render_template(&CategoriesTemplate {
            page_title: "Ticket Categories",
            active_page: "categories",
            has_categories: !categories.is_empty(),
            categories,
        }),
        Err(error) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Failed to load categories: {error}"),
        )
            .into_response(),
    }
}

async fn new_category_page() -> Response {
    match db::event_options() {
        Ok(events) => render_template(&NewCategoryTemplate {
            page_title: "Create Category",
            active_page: "categories",
            errors: Vec::new(),
            has_events: !events.is_empty(),
            events,
            form: NewCategory::default(),
        }),
        Err(error) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Failed to load events: {error}"),
        )
            .into_response(),
    }
}

async fn create_category(Form(form): Form<NewCategory>) -> Response {
    let errors = validate_category(&form);
    if !errors.is_empty() {
        let events = db::event_options().unwrap_or_default();
        return render_template(&NewCategoryTemplate {
            page_title: "Create Category",
            active_page: "categories",
            errors,
            has_events: !events.is_empty(),
            events,
            form,
        });
    }

    match db::create_category(&form) {
        Ok(_) => Redirect::to("/categories").into_response(),
        Err(error) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Failed to create category: {error}"),
        )
            .into_response(),
    }
}

async fn tickets_page() -> Response {
    match db::list_tickets() {
        Ok(tickets) => render_template(&TicketsTemplate {
            page_title: "Tickets",
            active_page: "tickets",
            has_tickets: !tickets.is_empty(),
            tickets,
        }),
        Err(error) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Failed to load tickets: {error}"),
        )
            .into_response(),
    }
}

async fn sell_ticket_page() -> Response {
    match db::sell_page_data() {
        Ok(data) => render_sell_ticket_page(Vec::new(), String::new(), SellTicketForm::default(), data),
        Err(error) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Failed to load selling form: {error}"),
        )
            .into_response(),
    }
}

async fn sell_ticket(Form(form): Form<SellTicketForm>) -> Response {
    let errors = validate_sell_ticket(&form);
    let page_data = match db::sell_page_data() {
        Ok(data) => data,
        Err(error) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("Failed to load selling form data: {error}"),
            )
                .into_response()
        }
    };

    if !errors.is_empty() {
        return render_sell_ticket_page(errors, String::new(), form, page_data);
    }

    match db::sell_ticket(&form) {
        Ok(ticket_id) => Redirect::to(&format!("/tickets/{ticket_id}")).into_response(),
        Err(error) => render_sell_ticket_page(
            vec![error.to_string()],
            String::new(),
            form,
            page_data,
        ),
    }
}

async fn ticket_detail_page(Path(ticket_id): Path<i64>) -> Response {
    match db::get_ticket_detail(ticket_id) {
        Ok(Some(ticket)) => render_template(&TicketDetailTemplate {
            page_title: format!("Ticket {}", ticket.ticket_code),
            active_page: "tickets",
            has_sale: ticket.sale.is_some(),
            has_checkin: ticket.checkin.is_some(),
            ticket,
        }),
        Ok(None) => (StatusCode::NOT_FOUND, "Ticket not found.").into_response(),
        Err(error) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Failed to load ticket: {error}"),
        )
            .into_response(),
    }
}

async fn scan_page() -> Response {
    render_scan_page(Vec::new(), None, String::new(), "", ScanForm::default())
}

async fn process_scan(Form(form): Form<ScanForm>) -> Response {
    match db::check_in_ticket(&form) {
        Ok(ScanOutcome {
            allowed,
            message,
            ticket,
        }) => {
            let class = if allowed { "scan-success" } else { "scan-error" };
            render_scan_page(Vec::new(), ticket, message, class, form)
        }
        Err(error) => render_scan_page(vec![error.to_string()], None, String::new(), "", form),
    }
}

fn render_sell_ticket_page(
    errors: Vec<String>,
    success_message: String,
    form: SellTicketForm,
    data: SellPageData,
) -> Response {
    render_template(&SellTicketTemplate {
        page_title: "Sell Ticket",
        active_page: "sell",
        has_events: !data.events.is_empty(),
        has_categories: !data.categories.is_empty(),
        payment_methods: PAYMENT_METHODS
            .iter()
            .map(|item| PaymentMethodOption {
                value: item.to_string(),
                selected: form.payment_method == *item,
            })
            .collect(),
        events: data.events,
        categories: data.categories,
        errors,
        success_message,
        form,
    })
}

fn render_scan_page(
    errors: Vec<String>,
    ticket: Option<TicketDetail>,
    outcome_message: String,
    outcome_class: &'static str,
    form: ScanForm,
) -> Response {
    render_template(&ScanTemplate {
        page_title: "Scan / Check-In",
        active_page: "scan",
        has_outcome: !outcome_message.is_empty(),
        has_ticket: ticket.is_some(),
        errors,
        outcome_message,
        outcome_class,
        form,
        ticket,
    })
}
