use maud::{html, Markup};

pub fn form_error() -> Markup {
    html! {
        div role="alert" data-form-error="true" class="hidden basis-full text-sm text-error" {}
    }
}
