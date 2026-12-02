use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::{error::ApiError, validation::FieldErrors};

pub const DEFAULT_PAGE: i64 = 1;
pub const DEFAULT_PER_PAGE: i64 = 20;
pub const MAX_PER_PAGE: i64 = 100;

#[derive(Debug, Deserialize, ToSchema)]
pub struct PaginationQuery {
    pub page: Option<i64>,
    pub per_page: Option<i64>,
}

#[derive(Debug, Clone, Copy)]
pub struct Pagination {
    pub page: i64,
    pub per_page: i64,
}

impl Pagination {
    pub fn from_query(query: &PaginationQuery) -> Result<Self, ApiError> {
        let page = query.page.unwrap_or(DEFAULT_PAGE);
        let per_page = query.per_page.unwrap_or(DEFAULT_PER_PAGE);

        let mut errors = FieldErrors::default();
        if page < 1 {
            errors.push("page", "must be greater than or equal to 1");
        }
        if !(1..=MAX_PER_PAGE).contains(&per_page) {
            errors.push("per_page", format!("must be between 1 and {MAX_PER_PAGE}"));
        }
        errors.finish()?;

        Ok(Self { page, per_page })
    }

    pub fn offset(self) -> i64 {
        (self.page - 1) * self.per_page
    }
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct Page<T> {
    pub items: Vec<T>,
    pub page: i64,
    pub per_page: i64,
    pub total: i64,
    pub total_pages: i64,
}

impl<T> Page<T> {
    pub fn new(items: Vec<T>, total: i64, pagination: Pagination) -> Self {
        let total_pages = if total == 0 {
            0
        } else {
            (total + pagination.per_page - 1) / pagination.per_page
        };
        Self {
            items,
            page: pagination.page,
            per_page: pagination.per_page,
            total,
            total_pages,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_applied() {
        let pagination = Pagination::from_query(&PaginationQuery {
            page: None,
            per_page: None,
        })
        .unwrap();
        assert_eq!(pagination.page, 1);
        assert_eq!(pagination.per_page, 20);
        assert_eq!(pagination.offset(), 0);
    }

    #[test]
    fn boundaries_are_validated() {
        assert!(
            Pagination::from_query(&PaginationQuery {
                page: Some(0),
                per_page: Some(20),
            })
            .is_err()
        );
        assert!(
            Pagination::from_query(&PaginationQuery {
                page: Some(1),
                per_page: Some(101),
            })
            .is_err()
        );
        assert!(
            Pagination::from_query(&PaginationQuery {
                page: Some(2),
                per_page: Some(100),
            })
            .is_ok()
        );
    }

    #[test]
    fn total_pages_are_computed() {
        let pagination = Pagination {
            page: 1,
            per_page: 20,
        };
        let page = Page::new(Vec::<i64>::new(), 0, pagination);
        assert_eq!(page.total_pages, 0);

        let page = Page::new(vec![1], 41, pagination);
        assert_eq!(page.total_pages, 3);
    }
}
