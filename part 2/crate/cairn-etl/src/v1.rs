//! V1's tables as typed rows, column for column. Where `cairn-core`
//! already types a value (the quote, order and customer statuses, a
//! return's reason), the row uses that type, so a value V1 accepted and
//! V2 will not is refused here, at the parse, with its row's key.
//! `Users` is read for one thing only: which rep sent each manufacturer
//! call. It is never loaded.

use crate::mdb::Table;
use crate::row::{Refused, Row};
use cairn_core::rma::Reason;
use cairn_core::{CustomerStatus, Date, OrderStatus, QuoteStatus};
use rust_decimal::Decimal;

pub struct CompanyInfo {
    pub id: i32,
    pub company_name: String,
    pub address1: Option<String>,
    pub address2: Option<String>,
    pub city: Option<String>,
    pub state: Option<String>,
    pub zip: Option<String>,
    pub country: Option<String>,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub website: Option<String>,
    pub default_tax_rate: Decimal,
    pub quote_terms: Option<String>,
    pub receipt_footer: Option<String>,
    pub manufacturer_api_url: Option<String>,
}

pub struct SalesRep {
    pub id: i32,
    pub first_name: String,
    pub last_name: String,
    pub title: Option<String>,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub extension: Option<String>,
    pub commission_rate: Decimal,
    pub hire_date: Option<Date>,
    pub active: bool,
    /// Not in V1: set from `decisions/reps-entra.csv` at the load.
    pub entra_upn: Option<String>,
}

pub struct Customer {
    pub id: i32,
    pub company_name: String,
    pub industry: Option<String>,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub website: Option<String>,
    pub bill: Address,
    pub ship: Address,
    pub assigned_rep_id: Option<i32>,
    pub payment_terms: Option<String>,
    pub tax_exempt: bool,
    pub status: CustomerStatus,
    pub customer_since: Option<Date>,
    pub notes: Option<String>,
}

pub struct Address {
    pub address: Option<String>,
    pub city: Option<String>,
    pub state: Option<String>,
    pub zip: Option<String>,
    pub country: Option<String>,
}

pub struct Contact {
    pub id: i32,
    pub customer_id: i32,
    pub first_name: Option<String>,
    pub last_name: Option<String>,
    pub title: Option<String>,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub mobile: Option<String>,
    pub is_primary: bool,
    pub notes: Option<String>,
}

pub struct Product {
    pub id: i32,
    pub sku: String,
    pub product_name: String,
    pub category: Option<String>,
    pub description: Option<String>,
    pub unit_price: Decimal,
    pub unit_cost: Option<Decimal>,
    pub firmware_version: Option<String>,
    pub lead_time_days: Option<i32>,
    pub active: bool,
}

pub struct Quote {
    pub id: i32,
    pub number: String,
    pub customer_id: i32,
    pub contact_id: Option<i32>,
    pub rep_id: i32,
    pub quote_date: Date,
    pub valid_until: Option<Date>,
    pub status: QuoteStatus,
    pub tax_rate: Decimal,
    pub shipping_cost: Decimal,
    pub terms: Option<String>,
    pub notes: Option<String>,
}

pub struct QuoteLine {
    pub id: i32,
    pub quote_id: i32,
    pub product_id: i32,
    pub description: Option<String>,
    pub quantity: i32,
    pub unit_price: Decimal,
    pub discount_pct: Decimal,
}

pub struct Order {
    pub id: i32,
    pub number: String,
    pub customer_id: i32,
    pub contact_id: Option<i32>,
    pub rep_id: i32,
    pub quote_id: Option<i32>,
    pub customer_po: Option<String>,
    pub order_date: Date,
    pub required_date: Option<Date>,
    pub ship_date: Option<Date>,
    pub status: OrderStatus,
    pub tax_rate: Decimal,
    pub shipping_cost: Decimal,
    pub ship_via: Option<String>,
    pub tracking_number: Option<String>,
    pub notes: Option<String>,
}

pub struct OrderLine {
    pub id: i32,
    pub order_id: i32,
    pub product_id: i32,
    pub description: Option<String>,
    pub quantity: i32,
    pub unit_price: Decimal,
    pub discount_pct: Decimal,
    pub serial_numbers: Option<String>,
}

pub struct Payment {
    pub id: i32,
    pub order_id: i32,
    pub payment_date: Date,
    pub amount: Decimal,
    pub method: Option<String>,
    pub reference: Option<String>,
    pub received_by_rep_id: Option<i32>,
    pub notes: Option<String>,
}

pub struct Activity {
    pub id: i32,
    pub customer_id: i32,
    pub contact_id: Option<i32>,
    pub rep_id: Option<i32>,
    pub activity_date: String,
    pub activity_type: Option<String>,
    pub subject: Option<String>,
    pub details: Option<String>,
    pub follow_up_date: Option<Date>,
    pub completed: bool,
}

pub struct PhoneMessage {
    pub id: i32,
    pub received_at: String,
    pub for_rep_id: Option<i32>,
    pub taken_by_rep_id: Option<i32>,
    pub customer_id: Option<i32>,
    pub caller_name: Option<String>,
    pub caller_company: Option<String>,
    pub caller_phone: Option<String>,
    pub message: Option<String>,
    pub urgent: bool,
    pub please_call_back: bool,
    pub will_call_again: bool,
    pub status: String,
    pub returned_at: Option<String>,
    pub return_notes: Option<String>,
}

pub struct Rma {
    pub id: i32,
    pub number: String,
    pub customer_id: i32,
    pub order_id: Option<i32>,
    pub product_id: Option<i32>,
    pub serial_number: Option<String>,
    pub opened_date: Date,
    pub opened_by_rep_id: Option<i32>,
    pub reason: Reason,
    pub extended_warranty: bool,
    pub description: Option<String>,
    pub status: String,
    pub disposition: Option<String>,
    pub manufacturer_ref: Option<String>,
    pub closed_date: Option<Date>,
}

pub struct ManufacturerCall {
    pub id: i32,
    pub order_id: i32,
    pub attempt: i32,
    pub sent_at: Option<String>,
    pub sent_by_user_id: Option<i32>,
    pub request_body: Option<String>,
    pub http_status: Option<i32>,
    pub response_body: Option<String>,
    pub error_text: Option<String>,
    pub manufacturer_ref: Option<String>,
}

/// Read for the user-to-rep mapping and the D06 report only. No
/// password leaves the file.
pub struct User {
    pub id: i32,
    pub name: String,
    pub rep_id: Option<i32>,
    pub active: bool,
}

/// Every V1 table, typed, and every value that would not type.
#[derive(Default)]
pub struct V1 {
    pub company: Vec<CompanyInfo>,
    pub reps: Vec<SalesRep>,
    pub customers: Vec<Customer>,
    pub contacts: Vec<Contact>,
    pub products: Vec<Product>,
    pub quotes: Vec<Quote>,
    pub quote_lines: Vec<QuoteLine>,
    pub orders: Vec<Order>,
    pub order_lines: Vec<OrderLine>,
    pub payments: Vec<Payment>,
    pub activities: Vec<Activity>,
    pub messages: Vec<PhoneMessage>,
    pub rmas: Vec<Rma>,
    pub calls: Vec<ManufacturerCall>,
    pub users: Vec<User>,
    pub refused: Vec<Refused>,
}

/// Parse every row of `table` with `parse`, keeping the ones that
/// parse and the refusal for each one that does not.
fn rows<T>(
    table: &Table,
    refused: &mut Vec<Refused>,
    parse: impl Fn(&Row) -> Result<T, Refused>,
) -> Vec<T> {
    let mut out = Vec::with_capacity(table.rows.len());
    for rec in &table.rows {
        match parse(&Row::new(table, rec)) {
            Ok(row) => out.push(row),
            Err(why) => refused.push(why),
        }
    }
    out
}

fn address(r: &Row, prefix: &str) -> Result<Address, Refused> {
    let col = |c: &str| format!("{prefix}{c}");
    Ok(Address {
        address: r.opt_text(&col("Address"))?,
        city: r.opt_text(&col("City"))?,
        state: r.opt_text(&col("State"))?,
        zip: r.opt_text(&col("Zip"))?,
        country: r.opt_text(&col("Country"))?,
    })
}

impl V1 {
    /// Add one exported table. A table V1 has and this does not know is
    /// an error, not a silent skip.
    pub fn add(&mut self, t: &Table) -> Result<(), String> {
        let r = &mut self.refused;
        match t.name.as_str() {
            "CompanyInfo" => {
                self.company = rows(t, r, |r| {
                    Ok(CompanyInfo {
                        id: r.int("CompanyInfoID")?,
                        company_name: r.text("CompanyName")?,
                        address1: r.opt_text("Address1")?,
                        address2: r.opt_text("Address2")?,
                        city: r.opt_text("City")?,
                        state: r.opt_text("State")?,
                        zip: r.opt_text("Zip")?,
                        country: r.opt_text("Country")?,
                        phone: r.opt_text("Phone")?,
                        email: r.opt_text("Email")?,
                        website: r.opt_text("Website")?,
                        default_tax_rate: r
                            .decimal("DefaultTaxRate")?,
                        quote_terms: r.opt_text("QuoteTerms")?,
                        receipt_footer: r
                            .opt_text("ReceiptFooter")?,
                        manufacturer_api_url: r
                            .opt_text("ManufacturerApiUrl")?,
                    })
                })
            }
            "SalesReps" => {
                self.reps = rows(t, r, |r| {
                    Ok(SalesRep {
                        id: r.int("RepID")?,
                        first_name: r.text("FirstName")?,
                        last_name: r.text("LastName")?,
                        title: r.opt_text("Title")?,
                        email: r.opt_text("Email")?,
                        phone: r.opt_text("Phone")?,
                        extension: r.opt_text("Extension")?,
                        commission_rate: r
                            .decimal("CommissionRate")?,
                        hire_date: r.opt_date("HireDate")?,
                        active: r.flag("Active")?,
                        entra_upn: None,
                    })
                })
            }
            "Customers" => {
                self.customers = rows(t, r, |r| {
                    Ok(Customer {
                        id: r.int("CustomerID")?,
                        company_name: r.text("CompanyName")?,
                        industry: r.opt_text("Industry")?,
                        phone: r.opt_text("Phone")?,
                        email: r.opt_text("Email")?,
                        website: r.opt_text("Website")?,
                        bill: address(r, "Bill")?,
                        ship: address(r, "Ship")?,
                        assigned_rep_id: r
                            .opt_int("AssignedRepID")?,
                        payment_terms: r.opt_text("PaymentTerms")?,
                        tax_exempt: r.flag("TaxExempt")?,
                        status: r.status("CustomerStatus")?,
                        customer_since: r
                            .opt_date("CustomerSince")?,
                        notes: r.opt_text("Notes")?,
                    })
                })
            }
            "Contacts" => {
                self.contacts = rows(t, r, |r| {
                    Ok(Contact {
                        id: r.int("ContactID")?,
                        customer_id: r.int("CustomerID")?,
                        first_name: r.opt_text("FirstName")?,
                        last_name: r.opt_text("LastName")?,
                        title: r.opt_text("Title")?,
                        email: r.opt_text("Email")?,
                        phone: r.opt_text("Phone")?,
                        mobile: r.opt_text("Mobile")?,
                        is_primary: r.flag("IsPrimary")?,
                        notes: r.opt_text("Notes")?,
                    })
                })
            }
            "Products" => {
                self.products = rows(t, r, |r| {
                    Ok(Product {
                        id: r.int("ProductID")?,
                        sku: r.text("SKU")?,
                        product_name: r.text("ProductName")?,
                        category: r.opt_text("Category")?,
                        description: r.opt_text("Description")?,
                        unit_price: r.decimal("UnitPrice")?,
                        unit_cost: r.opt_decimal("UnitCost")?,
                        firmware_version: r
                            .opt_text("FirmwareVersion")?,
                        lead_time_days: r.opt_int("LeadTimeDays")?,
                        active: r.flag("Active")?,
                    })
                })
            }
            "Quotes" => {
                self.quotes = rows(t, r, |r| {
                    Ok(Quote {
                        id: r.int("QuoteID")?,
                        number: r.text("QuoteNumber")?,
                        customer_id: r.int("CustomerID")?,
                        contact_id: r.opt_int("ContactID")?,
                        rep_id: r.int("RepID")?,
                        quote_date: r.date("QuoteDate")?,
                        valid_until: r.opt_date("ValidUntil")?,
                        status: r.status("QuoteStatus")?,
                        tax_rate: r.decimal("TaxRate")?,
                        shipping_cost: r.decimal("ShippingCost")?,
                        terms: r.opt_text("Terms")?,
                        notes: r.opt_text("Notes")?,
                    })
                })
            }
            "QuoteLines" => {
                self.quote_lines = rows(t, r, |r| {
                    Ok(QuoteLine {
                        id: r.int("QuoteLineID")?,
                        quote_id: r.int("QuoteID")?,
                        product_id: r.int("ProductID")?,
                        description: r.opt_text("LineDescription")?,
                        quantity: r.int("Quantity")?,
                        unit_price: r.decimal("UnitPrice")?,
                        discount_pct: r.decimal("DiscountPct")?,
                    })
                })
            }
            "Orders" => {
                self.orders = rows(t, r, |r| {
                    Ok(Order {
                        id: r.int("OrderID")?,
                        number: r.text("OrderNumber")?,
                        customer_id: r.int("CustomerID")?,
                        contact_id: r.opt_int("ContactID")?,
                        rep_id: r.int("RepID")?,
                        quote_id: r.opt_int("QuoteID")?,
                        customer_po: r.opt_text("CustomerPO")?,
                        order_date: r.date("OrderDate")?,
                        required_date: r.opt_date("RequiredDate")?,
                        ship_date: r.opt_date("ShipDate")?,
                        status: r.status("OrderStatus")?,
                        tax_rate: r.decimal("TaxRate")?,
                        shipping_cost: r.decimal("ShippingCost")?,
                        ship_via: r.opt_text("ShipVia")?,
                        tracking_number: r
                            .opt_text("TrackingNumber")?,
                        notes: r.opt_text("Notes")?,
                    })
                })
            }
            "OrderLines" => {
                self.order_lines = rows(t, r, |r| {
                    Ok(OrderLine {
                        id: r.int("OrderLineID")?,
                        order_id: r.int("OrderID")?,
                        product_id: r.int("ProductID")?,
                        description: r.opt_text("LineDescription")?,
                        quantity: r.int("Quantity")?,
                        unit_price: r.decimal("UnitPrice")?,
                        discount_pct: r.decimal("DiscountPct")?,
                        serial_numbers: r
                            .opt_text("SerialNumbers")?,
                    })
                })
            }
            "Payments" => {
                self.payments = rows(t, r, |r| {
                    Ok(Payment {
                        id: r.int("PaymentID")?,
                        order_id: r.int("OrderID")?,
                        payment_date: r.date("PaymentDate")?,
                        amount: r.decimal("Amount")?,
                        method: r.opt_text("PaymentMethod")?,
                        reference: r.opt_text("PaymentRef")?,
                        received_by_rep_id: r
                            .opt_int("ReceivedByRepID")?,
                        notes: r.opt_text("Notes")?,
                    })
                })
            }
            "Activities" => {
                self.activities = rows(t, r, |r| {
                    Ok(Activity {
                        id: r.int("ActivityID")?,
                        customer_id: r.int("CustomerID")?,
                        contact_id: r.opt_int("ContactID")?,
                        rep_id: r.opt_int("RepID")?,
                        activity_date: r.stamp("ActivityDate")?,
                        activity_type: r.opt_text("ActivityType")?,
                        subject: r.opt_text("Subject")?,
                        details: r.opt_text("Details")?,
                        follow_up_date: r.opt_date("FollowUpDate")?,
                        completed: r.flag("Completed")?,
                    })
                })
            }
            "PhoneMessages" => {
                self.messages = rows(t, r, |r| {
                    Ok(PhoneMessage {
                        id: r.int("MessageID")?,
                        received_at: r.stamp("ReceivedAt")?,
                        for_rep_id: r.opt_int("ForRepID")?,
                        taken_by_rep_id: r.opt_int("TakenByRepID")?,
                        customer_id: r.opt_int("CustomerID")?,
                        caller_name: r.opt_text("CallerName")?,
                        caller_company: r
                            .opt_text("CallerCompany")?,
                        caller_phone: r.opt_text("CallerPhone")?,
                        message: r.opt_text("Message")?,
                        urgent: r.flag("Urgent")?,
                        please_call_back: r.flag("PleaseCallBack")?,
                        will_call_again: r.flag("WillCallAgain")?,
                        status: r.text("MessageStatus")?,
                        returned_at: r.opt_stamp("ReturnedAt")?,
                        return_notes: r.opt_text("ReturnNotes")?,
                    })
                })
            }
            "RMAs" => {
                self.rmas = rows(t, r, |r| {
                    Ok(Rma {
                        id: r.int("RMAID")?,
                        number: r.text("RMANumber")?,
                        customer_id: r.int("CustomerID")?,
                        order_id: r.opt_int("OrderID")?,
                        product_id: r.opt_int("ProductID")?,
                        serial_number: r.opt_text("SerialNumber")?,
                        opened_date: r.date("OpenedDate")?,
                        opened_by_rep_id: r
                            .opt_int("OpenedByRepID")?,
                        reason: r.status("Reason")?,
                        extended_warranty: r
                            .flag("ExtendedWarranty")?,
                        description: r.opt_text("Description")?,
                        status: r.text("RMAStatus")?,
                        disposition: r.opt_text("Disposition")?,
                        manufacturer_ref: r
                            .opt_text("ManufacturerRef")?,
                        closed_date: r.opt_date("ClosedDate")?,
                    })
                })
            }
            "ManufacturerOrders" => {
                self.calls = rows(t, r, |r| {
                    Ok(ManufacturerCall {
                        id: r.int("MfrRequestID")?,
                        order_id: r.int("OrderID")?,
                        attempt: r.int("Attempt")?,
                        sent_at: r.opt_stamp("SentAt")?,
                        sent_by_user_id: r.opt_int("SentByUserID")?,
                        request_body: r.opt_text("RequestBody")?,
                        http_status: r.opt_int("HttpStatus")?,
                        response_body: r.opt_text("ResponseBody")?,
                        error_text: r.opt_text("ErrorText")?,
                        manufacturer_ref: r
                            .opt_text("ManufacturerRef")?,
                    })
                })
            }
            "Users" => {
                self.users = rows(t, r, |r| {
                    Ok(User {
                        id: r.int("UserID")?,
                        name: r.text("UserName")?,
                        rep_id: r.opt_int("RepID")?,
                        active: r.flag("Active")?,
                    })
                })
            }
            other => {
                return Err(format!(
                    "a table V2 does not know: {other}"
                ))
            }
        }
        Ok(())
    }

    /// Rows read, per table, in V1's names.
    pub fn counts(&self) -> Vec<(&'static str, usize)> {
        vec![
            ("Activities", self.activities.len()),
            ("CompanyInfo", self.company.len()),
            ("Contacts", self.contacts.len()),
            ("Customers", self.customers.len()),
            ("ManufacturerOrders", self.calls.len()),
            ("OrderLines", self.order_lines.len()),
            ("Orders", self.orders.len()),
            ("Payments", self.payments.len()),
            ("PhoneMessages", self.messages.len()),
            ("Products", self.products.len()),
            ("QuoteLines", self.quote_lines.len()),
            ("Quotes", self.quotes.len()),
            ("RMAs", self.rmas.len()),
            ("SalesReps", self.reps.len()),
            ("Users", self.users.len()),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn orders(csv: &str) -> V1 {
        let mut v1 = V1::default();
        v1.add(&Table::from_csv("Orders", csv).unwrap()).unwrap();
        v1
    }

    const HEAD: &str = "OrderID,OrderNumber,CustomerID,ContactID,\
RepID,QuoteID,CustomerPO,OrderDate,RequiredDate,ShipDate,OrderStatus,\
TaxRate,ShippingCost,ShipVia,TrackingNumber,Notes\n";

    #[test]
    fn money_is_exact_and_statuses_are_typed() {
        let v1 = orders(&format!(
            "{HEAD}2,\"SO-2026-0991\",2,2,2,2,\"BP-7781\",\
\"2026-09-09 00:00:00\",,,\"Shipped\",0.0825,75.0000,,,\n"
        ));
        let o = &v1.orders[0];
        assert_eq!(o.tax_rate.to_string(), "0.0825");
        assert_eq!(o.shipping_cost.to_string(), "75.0000");
        assert_eq!(o.status, OrderStatus::Shipped);
        assert_eq!(o.order_date.to_string(), "2026-09-09");
        assert!(v1.refused.is_empty());
    }

    #[test]
    fn a_retired_status_is_refused_with_its_row() {
        let v1 = orders(&format!(
            "{HEAD}1154,\"SO-2017-0100\",3,,4,,,\
\"2017-05-02 00:00:00\",,,\"Back Order\",0,0,,,\n"
        ));
        assert!(v1.orders.is_empty());
        let r = &v1.refused[0];
        assert_eq!(
            (r.table.as_str(), r.id, r.column.as_str()),
            ("Orders", Some(1154), "OrderStatus")
        );
        assert_eq!(r.value, "Back Order");
    }

    #[test]
    fn a_two_digit_year_is_refused_not_guessed() {
        let v1 = orders(&format!(
            "{HEAD}1,\"SO-2026-0920\",1,,1,,,\
\"08/25/26 00:00:00\",,,\"Invoiced\",0,150.0000,,,\n"
        ));
        let r = &v1.refused[0];
        assert_eq!(r.column, "OrderDate");
        assert_eq!(r.why, "not a YYYY-MM-DD date");
    }

    #[test]
    fn a_table_v2_does_not_know_is_an_error() {
        let t = Table::from_csv("Switchboard", "ID\n1\n").unwrap();
        assert!(V1::default().add(&t).is_err());
    }
}
