// Import the deserialization traits - Purpose: A visitor sees every object key
use serde::de::{DeserializeSeed, Deserializer, Error, MapAccess, SeqAccess, Visitor};
// Import JSON values - Purpose: The parsed result
use serde_json::{Map, Number, Value};

// Define the strict reader - Purpose: A marker that builds a value
struct StrictValue;

// Implement seeding - Purpose: Lets the reader recurse into itself
impl<'de> DeserializeSeed<'de> for StrictValue {
    // Declare the produced type - Purpose: An ordinary JSON value
    type Value = Value;
    // Define deserializing - Purpose: Accept any JSON type
    fn deserialize<D: Deserializer<'de>>(self, input: D) -> Result<Value, D::Error> {
        // Visit the input - Purpose: Dispatch by its type
        input.deserialize_any(StrictValue)
    }
}

// Implement the visitor - Purpose: One method per JSON type
impl<'de> Visitor<'de> for StrictValue {
    // Declare the produced type - Purpose: An ordinary JSON value
    type Value = Value;
    // Define the description - Purpose: Used in error messages
    fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
        // Write the description - Purpose: Any value is fine
        formatter.write_str("a JSON value")
    }
    // Define booleans - Purpose: Copy the value
    fn visit_bool<E: Error>(self, value: bool) -> Result<Value, E> { Ok(Value::Bool(value)) }
    // Define signed integers - Purpose: Copy the value
    fn visit_i64<E: Error>(self, value: i64) -> Result<Value, E> { Ok(Value::from(value)) }
    // Define unsigned integers - Purpose: Copy the value
    fn visit_u64<E: Error>(self, value: u64) -> Result<Value, E> { Ok(Value::from(value)) }
    // Define decimals - Purpose: Only finite numbers exist in JSON
    fn visit_f64<E: Error>(self, value: f64) -> Result<Value, E> { Ok(Number::from_f64(value).map(Value::Number).unwrap_or(Value::Null)) }
    // Define text - Purpose: Copy the value
    fn visit_str<E: Error>(self, value: &str) -> Result<Value, E> { Ok(Value::from(value)) }
    // Define null - Purpose: Copy the value
    fn visit_unit<E: Error>(self) -> Result<Value, E> { Ok(Value::Null) }
    // Define arrays - Purpose: Read every item strictly
    fn visit_seq<A: SeqAccess<'de>>(self, mut items: A) -> Result<Value, A::Error> {
        // Start a list - Purpose: Collect the items
        let mut list = Vec::new();
        // Loop block: read each item - Purpose: Recurse with the same rules
        while let Some(item) = items.next_element_seed(StrictValue)? {
            // Keep the item - Purpose: Order is preserved
            list.push(item);
        }
        // Return the array - Purpose: Hand it up
        Ok(Value::Array(list))
    }
    // Define objects - Purpose: Refuse a key seen twice
    fn visit_map<A: MapAccess<'de>>(self, mut entries: A) -> Result<Value, A::Error> {
        // Start an object - Purpose: Collect the entries
        let mut object = Map::new();
        // Loop block: read each key - Purpose: Then its value
        while let Some(key) = entries.next_key::<String>()? {
            // Conditional block: the key was seen - Purpose: A silent overwrite would hide data
            if object.contains_key(&key) {
                // Return the refusal - Purpose: Name the key
                return Err(A::Error::custom(format!("repeated key \"{}\"", key.escape_debug())));
            }
            // Read the value - Purpose: With the same rules
            let value = entries.next_value_seed(StrictValue)?;
            // Store the entry - Purpose: First and only occurrence
            object.insert(key, value);
        }
        // Return the object - Purpose: Hand it up
        Ok(Value::Object(object))
    }
}

// Define a function called strict_json_parse with bytes - Purpose: Parse one document, refusing repeated keys and trailing text
pub fn strict_json_parse(bytes: &[u8]) -> Result<Value, String> {
    // Create the reader - Purpose: Its built-in depth limit guards the stack
    let mut reader = serde_json::Deserializer::from_slice(bytes);
    // Read the value - Purpose: Report the problem as text
    let value = StrictValue.deserialize(&mut reader).map_err(|error| error.to_string())?;
    // Require the end - Purpose: Nothing may follow the document
    reader.end().map_err(|error| error.to_string())?;
    // Return the value - Purpose: Hand it to the caller
    Ok(value)
}
