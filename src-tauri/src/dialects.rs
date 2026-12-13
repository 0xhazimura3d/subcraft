//! Arabic Dialect Definitions and Whisper Prompt Priming Catalog.
//!
//! Whisper's decoder uses autoregressive generation. Supplying an initial prompt
//! in the target dialect with colloquial vocabulary primes the language model to
//! transcribe dialectal speech rather than forcing it into Modern Standard Arabic (MSA).

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DialectInfo {
    pub id: String,
    pub name_en: String,
    pub name_ar: String,
    pub flag: String,
    pub region: String,
    pub description: String,
    pub initial_prompt: String,
    pub keywords: Vec<String>,
}

pub fn list_dialects() -> Vec<DialectInfo> {
    vec![
        DialectInfo {
            id: "moroccan".into(),
            name_en: "Moroccan Darija".into(),
            name_ar: "الدارجة المغربية".into(),
            flag: "🇲🇦".into(),
            region: "المغرب العربي".into(),
            description: "اللهجة المغربية (الدارجة) مع مراعاة المفردات الشعبية والكلمات المقتبسة".into(),
            initial_prompt: concat!(
                "هادي هضرة ومحادثة بالدارجة المغربية: صافي واخا، مزيان بزاف، دابا، كيدير، شكون، والو، ",
                "علاش، كاين كاينا، بغيت، تبارك الله عليك، ما كاين مشكل، شنو كتعاود، ديالي ديالك، حيت، ",
                "غادي، دير، هادشي، عفاك، بالصحة والراحة، شكرا بزاف، راني هنا، بصح."
            ).into(),
            keywords: [
                "صافي", "واخا", "مزيان", "دابا", "بزاف", "والو", "علاش", "شكون",
                "كيدير", "كاين", "بغيت", "ديالي", "هادشي", "حيت", "غادي", "عفاك",
            ].iter().map(|s| s.to_string()).collect(),
        },
        DialectInfo {
            id: "egyptian".into(),
            name_en: "Egyptian Arabic".into(),
            name_ar: "العامية المصرية".into(),
            flag: "🇪🇬".into(),
            region: "مصر".into(),
            description: "اللهجة المصرية الدارجة مع الكلمات والتعبيرات اليومية".into(),
            initial_prompt: concat!(
                "ده حوار وكلام بالعامية المصرية: إيه ده، مش كده، عاوز عايزة، إزيك عامل إيه، كويس الحمد لله، ",
                "كده، علشان، دلوقتي، خلاص، أهو، ماشي، بص يا سيدي، مافيش حاجة، يعني، أوي، خالص، بقى، يلا بينا، ",
                "تمام كده، ربنا يخليك، معلش، ولا يهمك."
            ).into(),
            keywords: [
                "إيه", "مش", "عاوز", "عايز", "إزيك", "كده", "علشان", "دلوقتي",
                "خلاص", "ماشي", "أوي", "خالص", "بقى", "معلش", "يلا", "بص",
            ].iter().map(|s| s.to_string()).collect(),
        },
        DialectInfo {
            id: "levantine".into(),
            name_en: "Levantine Arabic".into(),
            name_ar: "اللهجة الشامية (سوريا، لبنان، فلسطين، الأردن)".into(),
            flag: "🇸🇾 🇱🇧 🇵🇸 🇯🇴".into(),
            region: "بلاد الشام".into(),
            description: "اللهجة الشامية المحكية في سوريا ولبنان وفلسطين والأردن".into(),
            initial_prompt: concat!(
                "هاد حديث ومحادثة باللهجة الشامية السورية واللبنانية والفلسطينية والأردنية: شو هاد، كيفك شو الأخبار، ",
                "شو في ما في، منيح كتير، هيك، بدك بدي، عم بيصير، هلا، تمام، ماشي الحال، ولا يهمك، ليش هيك، عن جد، ",
                "هلق، مبارح، تئبرني، يلا، ماشي، يسلمو."
            ).into(),
            keywords: [
                "شو", "كيفك", "منيح", "كتير", "هيك", "بدك", "بدي", "عم",
                "هلا", "ليش", "عن جد", "هلق", "مبارح", "يسلمو", "هاد",
            ].iter().map(|s| s.to_string()).collect(),
        },
        DialectInfo {
            id: "gulf".into(),
            name_en: "Gulf Arabic".into(),
            name_ar: "اللهجة الخليجية (السعودية، الكويت، الإمارات...)".into(),
            flag: "🇸🇦 🇦🇪 🇰🇼 🇶🇦".into(),
            region: "الخليج العربي".into(),
            description: "اللهجة الخليجية الدارجة في السعودية والكويت والإمارات وقطر والبحرين وعمان".into(),
            initial_prompt: concat!(
                "هذا كلام وسوالف باللهجة الخليجية السعودية والإماراتية والكويتية: وش دعوة، شلونك وش علومك، ",
                "عساك طيب، زين وايد، وش اخبارك، الحين، ما قصرت يا الغالي، تكفى، واجد، الله يعطيك العافية، ",
                "هلا والله، أبد والله، تسلم، طال عمرك، كذا، شسالفة."
            ).into(),
            keywords: [
                "وش", "شلونك", "شخبارك", "زين", "وايد", "واجد", "الحين", "تكفى",
                "أبد", "طال عمرك", "شسالفة", "ما قصرت", "يا الغالي", "هلا والله",
            ].iter().map(|s| s.to_string()).collect(),
        },
        DialectInfo {
            id: "algerian".into(),
            name_en: "Algerian Arabic".into(),
            name_ar: "الدارجة الجزائرية".into(),
            flag: "🇩🇿".into(),
            region: "المغرب العربي".into(),
            description: "الدارجة الجزائرية مع التعابير الشعبية".into(),
            initial_prompt: concat!(
                "هذي هدرة بالدارجة الجزائرية: واش راك، لاباس الحمد لله، بزاف، علاش، كفاش، برك، درك، حاب، ",
                "ماكان والو، صحا، راني هنا، مليح، واش كاين، يعطيك الصحة، قاع، هكذا."
            ).into(),
            keywords: [
                "واش", "لاباس", "بزاف", "علاش", "كفاش", "برك", "درك", "حاب",
                "والو", "صحا", "راني", "مليح", "قاع", "هكذا",
            ].iter().map(|s| s.to_string()).collect(),
        },
        DialectInfo {
            id: "tunisian".into(),
            name_en: "Tunisian Arabic".into(),
            name_ar: "الدارجة التونسية".into(),
            flag: "🇹🇳".into(),
            region: "المغرب العربي".into(),
            description: "الدارجة التونسية مع المفردات التونسية المميزة".into(),
            initial_prompt: concat!(
                "هذا كلام بالدارجة التونسية: شحوالك لاباس، برشا، يعيشك، فما، ما فماش، شبيك، علاش، باهي، ",
                "توا، هكا، شنوه، وينك، على سلامة، صحة، مايسالش، كيفاش."
            ).into(),
            keywords: [
                "شحوالك", "لاباس", "برشا", "يعيشك", "فما", "شبيك", "علاش", "باهي",
                "توا", "هكا", "شنوه", "وينك", "مايسالش", "كيفاش",
            ].iter().map(|s| s.to_string()).collect(),
        },
        DialectInfo {
            id: "msa".into(),
            name_en: "Modern Standard Arabic (MSA)".into(),
            name_ar: "اللغة العربية الفصحى".into(),
            flag: "🌐".into(),
            region: "العالم العربي".into(),
            description: "العربية الفصحى الرسمية والإخبارية".into(),
            initial_prompt: concat!(
                "نص باللغة العربية الفصحى: إن، قد، حيث أن، بينما، على الرغم من، وبالتالي، نظراً لـ، ",
                "بالإضافة إلى ذلك، تم الإعلان، صرح المتحدث، في هذا السياق، أكد المصدر، والسلام عليكم."
            ).into(),
            keywords: [
                "حيث", "بينما", "وبالتالي", "نظراً", "بالإضافة", "أكد", "صرح", "الرسمي",
            ].iter().map(|s| s.to_string()).collect(),
        },
        DialectInfo {
            id: "custom".into(),
            name_en: "Custom Dialect / Prompt".into(),
            name_ar: "لهجة مخصصة / نص تحضيري مخصص".into(),
            flag: "⚙️".into(),
            region: "مخصص".into(),
            description: "أدخل النص التحضيري والمفردات بنفسك لأي لهجة أو موضوع محدد".into(),
            initial_prompt: String::new(),
            keywords: Vec::new(),
        },
    ]
}

pub fn get_dialect(dialect_id: &str) -> DialectInfo {
    let all = list_dialects();
    all.iter()
        .find(|d| d.id == dialect_id)
        .cloned()
        .unwrap_or_else(|| all.into_iter().find(|d| d.id == "egyptian").unwrap())
}

pub fn build_prompt_with_keywords(
    dialect_id: &str,
    custom_prompt: &str,
    extra_keywords: &str,
) -> String {
    let dialect = get_dialect(dialect_id);
    let base_prompt = if !custom_prompt.trim().is_empty() {
        custom_prompt.trim().to_string()
    } else {
        dialect.initial_prompt
    };

    let kw = extra_keywords.trim();
    if !kw.is_empty() {
        if !base_prompt.is_empty() {
            return format!("{base_prompt} كلمات ومصطلحات هامة: {kw}");
        }
        return format!("كلمات ومصطلحات هامة: {kw}");
    }

    base_prompt
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_all_eight_dialects() {
        let all = list_dialects();
        assert_eq!(all.len(), 8);
        assert!(all.iter().any(|d| d.id == "moroccan"));
        assert!(all.iter().any(|d| d.id == "egyptian"));
        assert!(all.iter().any(|d| d.id == "custom"));
    }

    #[test]
    fn fallback_to_egyptian_for_unknown_dialect() {
        let d = get_dialect("unknown_dialect");
        assert_eq!(d.id, "egyptian");
    }

    #[test]
    fn builds_prompt_with_extra_keywords() {
        let p = build_prompt_with_keywords("moroccan", "", "الدار البيضاء، SubCraft");
        assert!(p.contains("بالدارجة المغربية"));
        assert!(p.contains("كلمات ومصطلحات هامة: الدار البيضاء، SubCraft"));

        let custom = build_prompt_with_keywords("custom", "", "برمجة");
        assert_eq!(custom, "كلمات ومصطلحات هامة: برمجة");
    }
}
