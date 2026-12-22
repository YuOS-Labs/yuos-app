// SPDX-License-Identifier: GPL-3.0-only

use yuos_settings_page as page;

use super::{applications, system};
#[cfg(any(feature = "page-date", feature = "page-region"))]
use super::time;

#[derive(Default)]
pub struct Page {
    entity: page::Entity,
}

impl page::Page<crate::pages::Message> for Page {
    fn set_id(&mut self, entity: page::Entity) {
        self.entity = entity;
    }

    fn info(&self) -> page::Info {
        page::Info::new("general", "preferences-system-symbolic").title(fl!("general"))
    }
}

impl page::AutoBind<crate::pages::Message> for Page {
    fn sub_pages(
        mut page: page::Insert<crate::pages::Message>,
    ) -> page::Insert<crate::pages::Message> {
        #[cfg(feature = "page-about")]
        {
            page = page.sub_page::<system::about::Page>();
        }
        #[cfg(feature = "page-users")]
        {
            page = page.sub_page::<system::machine::UpdatesPage>();
        }
        page = page.sub_page::<system::storage::Page>();
        #[cfg(feature = "page-date")]
        {
            page = page.sub_page::<time::date::Page>();
        }
        #[cfg(feature = "page-region")]
        {
            page = page.sub_page::<time::region::Page>();
        }
        page = page.sub_page::<applications::startup_apps::Page>();
        page = page.sub_page::<system::sharing::Page>();
        page.sub_page::<system::backup::Page>()
    }
}
