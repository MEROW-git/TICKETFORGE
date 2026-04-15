use std::{fs, path::Path};

use rusqlite::{params, Connection, OptionalExtension, Result};

use crate::{
    models::{
        CategoryOption, CheckinRecord, CountRow, DashboardStats, Event, EventOption,
        InventoryRow, NewCategory, NewEvent, RecentCheckin, ReportsData, RevenueRow, SaleRecord,
        ScanForm, ScanOutcome, SellPageData, SellTicketForm, TicketCategory, TicketDetail,
        TicketListItem,
    },
    utils::{
        current_timestamp, format_ticket_code, normalize_optional, parse_price, parse_quantity,
        validate_scan_fields,
    },
};

const DB_PATH: &str = "data/tickets.db";
const INIT_SQL: &str = include_str!("../migrations/001_init.sql");

pub fn init_database() -> Result<()> {
    ensure_data_dir();

    if database_needs_reset()? {
        backup_existing_database().map_err(|error| {
            rusqlite::Error::ToSqlConversionFailure(Box::new(error))
        })?;
    }

    let connection = open_connection()?;
    connection.execute_batch(INIT_SQL)?;

    Ok(())
}

pub fn open_connection() -> Result<Connection> {
    let connection = Connection::open(DB_PATH)?;
    connection.execute("PRAGMA foreign_keys = ON", [])?;
    Ok(connection)
}

pub fn list_events() -> Result<Vec<Event>> {
    let connection = open_connection()?;
    let mut statement = connection.prepare(
        "
        SELECT id, name, location, event_date, start_time, end_time, description, created_at
        FROM events
        ORDER BY event_date ASC, start_time ASC, id ASC
        ",
    )?;

    let rows = statement.query_map([], |row| {
        Ok(Event {
            id: row.get(0)?,
            name: row.get(1)?,
            location: row.get(2)?,
            event_date: row.get(3)?,
            start_time: row.get(4)?,
            end_time: row.get(5)?,
            description: row.get(6)?,
        })
    })?;

    rows.collect()
}

pub fn create_event(form: &NewEvent) -> Result<()> {
    let connection = open_connection()?;
    connection.execute(
        "
        INSERT INTO events (name, location, event_date, start_time, end_time, description, created_at)
        VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
        ",
        params![
            form.name.trim(),
            form.location.trim(),
            form.event_date.trim(),
            form.start_time.trim(),
            form.end_time.trim(),
            form.description.trim(),
            current_timestamp(),
        ],
    )?;

    Ok(())
}

pub fn event_options() -> Result<Vec<EventOption>> {
    let events = list_events()?;
    Ok(events
        .into_iter()
        .map(|event| EventOption {
            id: event.id,
            name: event.name,
            event_date: event.event_date,
        })
        .collect())
}

pub fn list_categories() -> Result<Vec<TicketCategory>> {
    let connection = open_connection()?;
    let mut statement = connection.prepare(
        "
        SELECT
            c.id,
            c.event_id,
            e.name,
            c.name,
            c.price,
            c.quantity_limit,
            COALESCE(SUM(CASE WHEN t.status IN ('Sold', 'CheckedIn') THEN 1 ELSE 0 END), 0) AS sold_count,
            c.created_at
        FROM ticket_categories c
        INNER JOIN events e ON e.id = c.event_id
        LEFT JOIN tickets t ON t.category_id = c.id
        GROUP BY c.id, c.event_id, e.name, c.name, c.price, c.quantity_limit, c.created_at
        ORDER BY e.event_date ASC, e.name ASC, c.name ASC
        ",
    )?;

    let rows = statement.query_map([], |row| {
        let quantity_limit: i64 = row.get(5)?;
        let sold_count: i64 = row.get(6)?;

        Ok(TicketCategory {
            event_name: row.get(2)?,
            name: row.get(3)?,
            price: row.get(4)?,
            quantity_limit,
            sold_count,
            remaining_count: quantity_limit - sold_count,
        })
    })?;

    rows.collect()
}

pub fn category_options() -> Result<Vec<CategoryOption>> {
    let connection = open_connection()?;
    let mut statement = connection.prepare(
        "
        SELECT
            c.id,
            c.event_id,
            e.name,
            c.name,
            c.price,
            c.quantity_limit,
            COALESCE(SUM(CASE WHEN t.status IN ('Sold', 'CheckedIn') THEN 1 ELSE 0 END), 0) AS sold_count
        FROM ticket_categories c
        INNER JOIN events e ON e.id = c.event_id
        LEFT JOIN tickets t ON t.category_id = c.id
        GROUP BY c.id, c.event_id, e.name, c.name, c.price, c.quantity_limit
        ORDER BY e.event_date ASC, e.name ASC, c.name ASC
        ",
    )?;

    let rows = statement.query_map([], |row| {
        Ok(CategoryOption {
            id: row.get(0)?,
            event_id: row.get(1)?,
            event_name: row.get(2)?,
            name: row.get(3)?,
            price: row.get(4)?,
            quantity_limit: row.get(5)?,
            sold_count: row.get(6)?,
        })
    })?;

    rows.collect()
}

pub fn create_category(form: &NewCategory) -> Result<()> {
    let connection = open_connection()?;
    let price = parse_price(&form.price).map_err(to_sql_error)?;
    let quantity_limit = parse_quantity(&form.quantity_limit).map_err(to_sql_error)?;

    connection.execute(
        "
        INSERT INTO ticket_categories (event_id, name, price, quantity_limit, created_at)
        VALUES (?1, ?2, ?3, ?4, ?5)
        ",
        params![
            form.event_id,
            form.name.trim(),
            price,
            quantity_limit,
            current_timestamp()
        ],
    )?;

    Ok(())
}

pub fn sell_page_data() -> Result<SellPageData> {
    Ok(SellPageData {
        events: event_options()?,
        categories: category_options()?,
    })
}

pub fn sell_ticket(form: &SellTicketForm) -> Result<i64> {
    let connection = open_connection()?;
    let category = connection
        .query_row(
            "
            SELECT
                c.id,
                c.event_id,
                e.name,
                c.name,
                c.price,
                c.quantity_limit,
                COALESCE(SUM(CASE WHEN t.status IN ('Sold', 'CheckedIn') THEN 1 ELSE 0 END), 0) AS sold_count
            FROM ticket_categories c
            INNER JOIN events e ON e.id = c.event_id
            LEFT JOIN tickets t ON t.category_id = c.id
            WHERE c.id = ?1
            GROUP BY c.id, c.event_id, e.name, c.name, c.price, c.quantity_limit
            ",
            params![form.category_id],
            |row| {
                Ok(CategoryOption {
                    id: row.get(0)?,
                    event_id: row.get(1)?,
                    event_name: row.get(2)?,
                    name: row.get(3)?,
                    price: row.get(4)?,
                    quantity_limit: row.get(5)?,
                    sold_count: row.get(6)?,
                })
            },
        )
        .optional()?
        .ok_or(rusqlite::Error::QueryReturnedNoRows)?;

    if category.event_id != form.event_id {
        return Err(to_sql_error("Selected category does not belong to the selected event.".to_string()));
    }

    if category.sold_count >= category.quantity_limit {
        return Err(to_sql_error("This category is sold out.".to_string()));
    }

    let customer_id = find_or_create_customer(
        &connection,
        form.customer_name.trim(),
        normalize_optional(&form.customer_phone),
        normalize_optional(&form.customer_email),
    )?;

    let ticket_code = next_ticket_code(&connection)?;
    let now = current_timestamp();
    let qr_data = ticket_code.clone();
    let created_at = now.clone();

    connection.execute(
        "
        INSERT INTO tickets (
            ticket_code, event_id, category_id, customer_id, sale_price, status,
            qr_data, sold_at, checked_in_at, created_at
        ) VALUES (?1, ?2, ?3, ?4, ?5, 'Sold', ?6, ?7, NULL, ?8)
        ",
        params![
            ticket_code,
            form.event_id,
            form.category_id,
            customer_id,
            category.price,
            qr_data,
            now,
            created_at
        ],
    )?;

    let ticket_id = connection.last_insert_rowid();

    connection.execute(
        "
        INSERT INTO sales (ticket_id, customer_id, amount, payment_method, sold_by, sold_at)
        VALUES (?1, ?2, ?3, ?4, ?5, ?6)
        ",
        params![
            ticket_id,
            customer_id,
            category.price,
            form.payment_method.trim(),
            form.sold_by.trim(),
            current_timestamp()
        ],
    )?;

    Ok(ticket_id)
}

pub fn list_tickets() -> Result<Vec<TicketListItem>> {
    let connection = open_connection()?;
    let mut statement = connection.prepare(
        "
        SELECT
            t.id,
            t.ticket_code,
            e.name,
            c.name,
            cu.full_name,
            t.sale_price,
            t.status,
            t.sold_at
        FROM tickets t
        INNER JOIN events e ON e.id = t.event_id
        INNER JOIN ticket_categories c ON c.id = t.category_id
        INNER JOIN customers cu ON cu.id = t.customer_id
        ORDER BY t.sold_at DESC, t.id DESC
        ",
    )?;

    let rows = statement.query_map([], |row| {
        Ok(TicketListItem {
            id: row.get(0)?,
            ticket_code: row.get(1)?,
            event_name: row.get(2)?,
            category_name: row.get(3)?,
            customer_name: row.get(4)?,
            sale_price: row.get(5)?,
            status: row.get(6)?,
            sold_at: row.get(7)?,
        })
    })?;

    rows.collect()
}

pub fn get_ticket_detail(ticket_id: i64) -> Result<Option<TicketDetail>> {
    let connection = open_connection()?;
    let mut detail = connection
        .query_row(
            "
            SELECT
                t.id,
                t.ticket_code,
                e.name,
                e.location,
                e.event_date,
                e.start_time,
                e.end_time,
                c.name,
                cu.full_name,
                cu.phone,
                cu.email,
                t.sale_price,
                t.status,
                t.qr_data,
                t.sold_at,
                t.checked_in_at,
                t.created_at
            FROM tickets t
            INNER JOIN events e ON e.id = t.event_id
            INNER JOIN ticket_categories c ON c.id = t.category_id
            INNER JOIN customers cu ON cu.id = t.customer_id
            WHERE t.id = ?1
            ",
            params![ticket_id],
            |row| {
                Ok(TicketDetail {
                    ticket_code: row.get(1)?,
                    event_name: row.get(2)?,
                    location: row.get(3)?,
                    event_date: row.get(4)?,
                    start_time: row.get(5)?,
                    end_time: row.get(6)?,
                    category_name: row.get(7)?,
                    customer_name: row.get(8)?,
                    customer_phone: row.get(9)?,
                    customer_email: row.get(10)?,
                    sale_price: row.get(11)?,
                    status: row.get(12)?,
                    qr_data: row.get(13)?,
                    sold_at: row.get(14)?,
                    checked_in_at: row.get(15)?,
                    sale: None,
                    checkin: None,
                })
            },
        )
        .optional()?;

    if let Some(ticket) = detail.as_mut() {
        ticket.sale = connection
            .query_row(
                "
                SELECT payment_method, sold_by, sold_at, amount
                FROM sales
                WHERE ticket_id = ?1
                ORDER BY id DESC
                LIMIT 1
                ",
                params![ticket_id],
                |row| {
                    Ok(SaleRecord {
                        payment_method: row.get(0)?,
                        sold_by: row.get(1)?,
                        sold_at: row.get(2)?,
                        amount: row.get(3)?,
                    })
                },
            )
            .optional()?;

        ticket.checkin = connection
            .query_row(
                "
                SELECT checked_in_by, checked_in_at, gate_name, note
                FROM checkins
                WHERE ticket_id = ?1
                ORDER BY id DESC
                LIMIT 1
                ",
                params![ticket_id],
                |row| {
                    Ok(CheckinRecord {
                        checked_in_by: row.get(0)?,
                        checked_in_at: row.get(1)?,
                        gate_name: row.get(2)?,
                        note: row.get(3)?,
                    })
                },
            )
            .optional()?;
    }

    Ok(detail)
}

pub fn check_in_ticket(form: &ScanForm) -> Result<ScanOutcome> {
    let validation_errors = validate_scan_fields(&form.ticket_code, &form.checked_in_by, &form.gate_name);
    if !validation_errors.is_empty() {
        return Ok(ScanOutcome {
            allowed: false,
            message: validation_errors.join(" "),
            ticket: None,
        });
    }

    let connection = open_connection()?;
    let ticket_id = connection
        .query_row(
            "SELECT id FROM tickets WHERE ticket_code = ?1",
            params![form.ticket_code.trim()],
            |row| row.get::<_, i64>(0),
        )
        .optional()?;

    let Some(ticket_id) = ticket_id else {
        return Ok(ScanOutcome {
            allowed: false,
            message: "Invalid ticket code. No matching ticket was found.".to_string(),
            ticket: None,
        });
    };

    let current_status: String = connection.query_row(
        "SELECT status FROM tickets WHERE id = ?1",
        params![ticket_id],
        |row| row.get(0),
    )?;

    if current_status == "CheckedIn" {
        return Ok(ScanOutcome {
            allowed: false,
            message: "Ticket already used. Duplicate entry is not allowed.".to_string(),
            ticket: get_ticket_detail(ticket_id)?,
        });
    }

    if current_status != "Sold" {
        return Ok(ScanOutcome {
            allowed: false,
            message: format!("Ticket cannot be checked in because its status is {current_status}."),
            ticket: get_ticket_detail(ticket_id)?,
        });
    }

    let now = current_timestamp();
    connection.execute(
        "
        UPDATE tickets
        SET status = 'CheckedIn', checked_in_at = ?1
        WHERE id = ?2
        ",
        params![now, ticket_id],
    )?;

    connection.execute(
        "
        INSERT INTO checkins (ticket_id, checked_in_by, checked_in_at, gate_name, note)
        VALUES (?1, ?2, ?3, ?4, ?5)
        ",
        params![
            ticket_id,
            form.checked_in_by.trim(),
            current_timestamp(),
            form.gate_name.trim(),
            normalize_optional(&form.note),
        ],
    )?;

    Ok(ScanOutcome {
        allowed: true,
        message: "Ticket validated successfully. Entry allowed.".to_string(),
        ticket: get_ticket_detail(ticket_id)?,
    })
}

pub fn dashboard_stats() -> Result<DashboardStats> {
    let connection = open_connection()?;
    let total_tickets = count_query(&connection, "SELECT COUNT(*) FROM tickets", [])?;
    let total_sold = count_query(
        &connection,
        "SELECT COUNT(*) FROM tickets WHERE status IN ('Sold', 'CheckedIn')",
        [],
    )?;
    let total_checked_in = count_query(
        &connection,
        "SELECT COUNT(*) FROM tickets WHERE status = 'CheckedIn'",
        [],
    )?;
    let total_capacity = count_query(&connection, "SELECT COALESCE(SUM(quantity_limit), 0) FROM ticket_categories", [])?;
    let total_revenue: f64 = connection.query_row(
        "SELECT COALESCE(SUM(amount), 0.0) FROM sales",
        [],
        |row| row.get(0),
    )?;

    let recent_sales = recent_sales(&connection)?;
    let recent_checkins = recent_checkins(&connection)?;

    Ok(DashboardStats {
        total_tickets,
        total_sold,
        total_checked_in,
        total_remaining: total_capacity - total_sold,
        total_revenue,
        recent_sales,
        recent_checkins,
    })
}

pub fn reports_data() -> Result<ReportsData> {
    let connection = open_connection()?;

    Ok(ReportsData {
        tickets_by_event: count_rows(
            &connection,
            "
            SELECT e.name, COUNT(t.id)
            FROM events e
            LEFT JOIN tickets t ON t.event_id = e.id
            GROUP BY e.id, e.name
            ORDER BY e.event_date ASC, e.name ASC
            ",
        )?,
        tickets_by_category: count_rows(
            &connection,
            "
            SELECT e.name || ' - ' || c.name, COUNT(t.id)
            FROM ticket_categories c
            INNER JOIN events e ON e.id = c.event_id
            LEFT JOIN tickets t ON t.category_id = c.id
            GROUP BY c.id, e.name, c.name
            ORDER BY e.event_date ASC, e.name ASC, c.name ASC
            ",
        )?,
        sold_vs_checked_in: count_rows(
            &connection,
            "
            SELECT status, COUNT(*)
            FROM tickets
            WHERE status IN ('Sold', 'CheckedIn')
            GROUP BY status
            ORDER BY status ASC
            ",
        )?,
        revenue_by_category: revenue_rows(
            &connection,
            "
            SELECT e.name || ' - ' || c.name, COALESCE(SUM(s.amount), 0.0)
            FROM ticket_categories c
            INNER JOIN events e ON e.id = c.event_id
            LEFT JOIN tickets t ON t.category_id = c.id
            LEFT JOIN sales s ON s.ticket_id = t.id
            GROUP BY c.id, e.name, c.name
            ORDER BY e.event_date ASC, e.name ASC, c.name ASC
            ",
        )?,
        revenue_by_event: revenue_rows(
            &connection,
            "
            SELECT e.name, COALESCE(SUM(s.amount), 0.0)
            FROM events e
            LEFT JOIN tickets t ON t.event_id = e.id
            LEFT JOIN sales s ON s.ticket_id = t.id
            GROUP BY e.id, e.name
            ORDER BY e.event_date ASC, e.name ASC
            ",
        )?,
        remaining_by_category: inventory_rows(&connection)?,
    })
}

fn recent_sales(connection: &Connection) -> Result<Vec<TicketListItem>> {
    let mut statement = connection.prepare(
        "
        SELECT
            t.id,
            t.ticket_code,
            e.name,
            c.name,
            cu.full_name,
            t.sale_price,
            t.status,
            t.sold_at
        FROM tickets t
        INNER JOIN events e ON e.id = t.event_id
        INNER JOIN ticket_categories c ON c.id = t.category_id
        INNER JOIN customers cu ON cu.id = t.customer_id
        ORDER BY t.sold_at DESC, t.id DESC
        LIMIT 5
        ",
    )?;

    let rows = statement.query_map([], |row| {
        Ok(TicketListItem {
            id: row.get(0)?,
            ticket_code: row.get(1)?,
            event_name: row.get(2)?,
            category_name: row.get(3)?,
            customer_name: row.get(4)?,
            sale_price: row.get(5)?,
            status: row.get(6)?,
            sold_at: row.get(7)?,
        })
    })?;

    rows.collect()
}

fn recent_checkins(connection: &Connection) -> Result<Vec<RecentCheckin>> {
    let mut statement = connection.prepare(
        "
        SELECT
            t.ticket_code,
            e.name,
            cu.full_name,
            ch.gate_name,
            ch.checked_in_at
        FROM checkins ch
        INNER JOIN tickets t ON t.id = ch.ticket_id
        INNER JOIN events e ON e.id = t.event_id
        INNER JOIN customers cu ON cu.id = t.customer_id
        ORDER BY ch.checked_in_at DESC, ch.id DESC
        LIMIT 5
        ",
    )?;

    let rows = statement.query_map([], |row| {
        Ok(RecentCheckin {
            ticket_code: row.get(0)?,
            event_name: row.get(1)?,
            customer_name: row.get(2)?,
            gate_name: row.get(3)?,
            checked_in_at: row.get(4)?,
        })
    })?;

    rows.collect()
}

fn count_query<P>(connection: &Connection, sql: &str, params: P) -> Result<i64>
where
    P: rusqlite::Params,
{
    connection.query_row(sql, params, |row| row.get(0))
}

fn count_rows(connection: &Connection, sql: &str) -> Result<Vec<CountRow>> {
    let mut statement = connection.prepare(sql)?;
    let rows = statement.query_map([], |row| {
        Ok(CountRow {
            label: row.get(0)?,
            count: row.get(1)?,
        })
    })?;

    rows.collect()
}

fn revenue_rows(connection: &Connection, sql: &str) -> Result<Vec<RevenueRow>> {
    let mut statement = connection.prepare(sql)?;
    let rows = statement.query_map([], |row| {
        Ok(RevenueRow {
            label: row.get(0)?,
            amount: row.get(1)?,
        })
    })?;

    rows.collect()
}

fn inventory_rows(connection: &Connection) -> Result<Vec<InventoryRow>> {
    let mut statement = connection.prepare(
        "
        SELECT
            e.name || ' - ' || c.name,
            c.quantity_limit,
            COALESCE(SUM(CASE WHEN t.status IN ('Sold', 'CheckedIn') THEN 1 ELSE 0 END), 0) AS sold
        FROM ticket_categories c
        INNER JOIN events e ON e.id = c.event_id
        LEFT JOIN tickets t ON t.category_id = c.id
        GROUP BY c.id, e.name, c.name, c.quantity_limit
        ORDER BY e.event_date ASC, e.name ASC, c.name ASC
        ",
    )?;

    let rows = statement.query_map([], |row| {
        let quantity_limit: i64 = row.get(1)?;
        let sold: i64 = row.get(2)?;

        Ok(InventoryRow {
            label: row.get(0)?,
            quantity_limit,
            sold,
            remaining: quantity_limit - sold,
        })
    })?;

    rows.collect()
}

fn next_ticket_code(connection: &Connection) -> Result<String> {
    let count: i64 = connection.query_row(
        "SELECT COUNT(*) FROM tickets WHERE substr(ticket_code, 5, 8) = strftime('%Y%m%d', 'now', 'localtime')",
        [],
        |row| row.get(0),
    )?;

    Ok(format_ticket_code((count as u32) + 1))
}

fn find_or_create_customer(
    connection: &Connection,
    full_name: &str,
    phone: Option<String>,
    email: Option<String>,
) -> Result<i64> {
    let customer_id = connection
        .query_row(
            "
            SELECT id
            FROM customers
            WHERE full_name = ?1
              AND COALESCE(phone, '') = COALESCE(?2, '')
              AND COALESCE(email, '') = COALESCE(?3, '')
            LIMIT 1
            ",
            params![full_name, phone.clone(), email.clone()],
            |row| row.get::<_, i64>(0),
        )
        .optional()?;

    if let Some(customer_id) = customer_id {
        return Ok(customer_id);
    }

    connection.execute(
        "
        INSERT INTO customers (full_name, phone, email, created_at)
        VALUES (?1, ?2, ?3, ?4)
        ",
        params![full_name, phone, email, current_timestamp()],
    )?;

    Ok(connection.last_insert_rowid())
}

fn ensure_data_dir() {
    let data_dir = Path::new("data");

    if !data_dir.exists() {
        fs::create_dir_all(data_dir).expect("failed to create data directory");
    }
}

fn database_needs_reset() -> Result<bool> {
    if !Path::new(DB_PATH).exists() {
        return Ok(false);
    }

    let connection = open_connection()?;
    let has_tickets_table: Option<String> = connection
        .query_row(
            "SELECT name FROM sqlite_master WHERE type = 'table' AND name = 'tickets' LIMIT 1",
            [],
            |row| row.get(0),
        )
        .optional()?;

    let Some(_) = has_tickets_table else {
        return Ok(false);
    };

    let mut statement = connection.prepare("PRAGMA table_info(tickets)")?;
    let columns = statement.query_map([], |row| row.get::<_, String>(1))?;

    let mut has_event_id = false;
    let mut has_category_id = false;
    let mut has_customer_id = false;

    for column in columns {
        let name = column?;
        if name == "event_id" {
            has_event_id = true;
        }
        if name == "category_id" {
            has_category_id = true;
        }
        if name == "customer_id" {
            has_customer_id = true;
        }
    }

    Ok(!(has_event_id && has_category_id && has_customer_id))
}

fn backup_existing_database() -> std::io::Result<()> {
    if !Path::new(DB_PATH).exists() {
        return Ok(());
    }

    let backup_path = format!("data/tickets.legacy-backup-{}.db", safe_timestamp_for_filename());
    fs::rename(DB_PATH, backup_path)
}

fn safe_timestamp_for_filename() -> String {
    current_timestamp()
        .replace('-', "")
        .replace(':', "")
        .replace(' ', "-")
}

fn to_sql_error(message: String) -> rusqlite::Error {
    rusqlite::Error::ToSqlConversionFailure(Box::new(std::io::Error::new(
        std::io::ErrorKind::InvalidInput,
        message,
    )))
}
