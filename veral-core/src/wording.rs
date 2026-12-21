//! The faults that the schema's own rules and the data files both raise, so that each is worded in one place.
use crate::fault::{Check, Fault};
use crate::schema::{Class, Enumeration, Schema};
use crate::span::Word;
use crate::suggest::did_you_mean;

/// A field that the class does not have.
pub(crate) fn unknown_field(file: usize, class: &Class, word: &Word) -> Fault {
    let sentence = format!(
        "The class {} has no field called `{}`.",
        class.name.text, word.text
    );
    Fault::new(Check::UnknownField, file, word.span, sentence)
        .note(fields_of(class))
        .maybe_note(did_you_mean(&word.text, &class.field_names()))
}

/// The line that lists the fields of a class.
pub(crate) fn fields_of(class: &Class) -> String {
    format!(
        "Fields of {}: {}",
        class.name.text,
        class.field_names().join(", ")
    )
}

/// A class name that the schema does not define.
pub(crate) fn unknown_class(file: usize, schema: &Schema, word: &Word) -> Fault {
    let names: Vec<&str> = schema
        .classes
        .iter()
        .map(|class| class.name.text.as_str())
        .collect();
    Fault::new(
        Check::UnknownClass,
        file,
        word.span,
        format!("No class is called `{}`.", word.text),
    )
    .note(format!("Classes: {}", names.join(", ")))
    .maybe_note(did_you_mean(&word.text, &names))
}

/// A value that the enum does not have.
pub(crate) fn unknown_value(file: usize, enumeration: &Enumeration, word: &Word) -> Fault {
    let values: Vec<&str> = enumeration
        .values
        .iter()
        .map(|value| value.text.as_str())
        .collect();
    let sentence = format!("`{}` is not a value of {}.", word.text, enumeration.name.text);
    Fault::new(Check::UnknownValue, file, word.span, sentence)
        .note(format!("Expected one of: {}", values.join(", ")))
        .maybe_note(did_you_mean(&word.text, &values))
}
