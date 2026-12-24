// Import the random sequence - Purpose: Names are drawn from the seed
use crate::random_sequence::RandomSequence;

// Declare the built-in topics - Purpose: Everyday subjects that a policy or manual might or might not cover
pub const TOPICS: &str = "parking permits,sabbatical leave,relocation allowance,warranty transfer,gift card expiry,pet insurance,overtime pay,guest wireless access,data retention,password rotation,travel reimbursement,childcare subsidy,dress code,conference attendance,tuition assistance,loyalty points,student discounts,bulk pricing,export restrictions,battery disposal,fire drills,visitor badges,remote work,equipment loans,software licensing,bicycle storage,meal vouchers,jury duty,bereavement leave,parental leave,stock options,pension contributions,expense approval,vendor onboarding,incident escalation,accessibility requests,translation services,installment payments,price matching,late fees,cancellation charges,subscription renewal,account closure,identity verification,cookie consent,whistleblower protection,harassment complaints,performance reviews,promotion criteria,referral bonuses,volunteer days,flu vaccination,ergonomic assessments,locker assignment,mail forwarding,insurance claims,damaged shipments,customs duties,carbon offsets,recycling bins,beta testing,encryption keys,backup frequency,uptime guarantees,support hours,onsite training,certificate renewal,trade-in credit,rental deposits,smoking areas,emergency contacts,holiday closures,shift swapping,commuter benefits,phone stipends,charity matching,internship applications,probation periods,notice periods,severance terms,copyright ownership,photo releases,drone usage,food allergies";

// Declare the first parts of invented names - Purpose: Combined with the second parts
const STARTS: [&str; 16] = ["Vel", "Quor", "Brin", "Zal", "Mer", "Tov", "Ilk", "Dray", "Fen", "Ostr", "Kav", "Pell", "Sul", "Yar", "Norv", "Crisp"];
// Declare the last parts of invented names - Purpose: Make a plausible proper noun
const ENDS: [&str; 16] = ["adine", "worth", "ley", "mont", "ovar", "enby", "stead", "ique", "arro", "dell", "wick", "onne", "ham", "sari", "ford", "ulen"];

// Define a function called name_bank_invented_name with a sequence - Purpose: Make one proper noun that is very unlikely to exist in the corpus
pub fn name_bank_invented_name(random: &mut RandomSequence) -> String {
    // Return a start and an end - Purpose: Absence is still checked by the caller
    format!("{}{}", STARTS[random.random_sequence_below(STARTS.len())], ENDS[random.random_sequence_below(ENDS.len())])
}
