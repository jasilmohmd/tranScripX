//! Deterministic display transliteration. Keep code switches, numbers and names as spoken.
fn consonant(c: char) -> Option<&'static str> {
    Some(match c {
        'ക'=>"k", 'ഖ'=>"kh", 'ഗ'=>"g", 'ഘ'=>"gh", 'ങ'=>"ng",
        'ച'=>"ch", 'ഛ'=>"chh", 'ജ'=>"j", 'ഝ'=>"jh", 'ഞ'=>"nj",
        'ട'=>"t", 'ഠ'=>"th", 'ഡ'=>"d", 'ഢ'=>"dh", 'ണ'=>"n",
        'ത'=>"th", 'ഥ'=>"th", 'ദ'=>"d", 'ധ'=>"dh", 'ന'|'ഩ'=>"n",
        'പ'=>"p", 'ഫ'=>"ph", 'ബ'=>"b", 'ഭ'=>"bh", 'മ'=>"m",
        'യ'=>"y", 'ര'=>"r", 'ല'=>"l", 'വ'=>"v", 'ശ'|'ഷ'=>"sh",
        'സ'=>"s", 'ഹ'=>"h", 'ള'=>"l", 'ഴ'=>"zh", 'റ'=>"r",
        _=>return None,
    })
}

fn vowel_mark(c: char) -> Option<&'static str> {
    Some(match c {
        'ാ'=>"aa", 'ി'=>"i", 'ീ'=>"ee",
        'ു'=>"u", 'ൂ'=>"oo", 'ൃ'|'ൄ'=>"ri",
        'െ'=>"e", 'േ'=>"e", 'ൈ'=>"ai",
        'ൊ'=>"o", 'ോ'=>"o", 'ൗ'|'ൌ'=>"au",
        _=>return None,
    })
}

pub fn latin(text: &str) -> String {
    let mut out = String::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if let Some(root) = consonant(c) {
            out.push_str(root);
            if chars.next_if_eq(&'്').is_some() {
                if chars.peek().is_none_or(|c| !c.is_alphabetic() && *c != '\u{200d}')
                    && matches!(c,'ക'|'പ'|'ത'|'ട'|'ച'|'ണ'|'ന'|'റ') {
                    out.push('u');
                }
            } else if chars.peek().copied().and_then(vowel_mark).is_none() {
                out.push('a');
            }
            continue;
        }
        // Some ASR drafts emit adjacent vowel signs. Preserve both readings
        // in Latin characters and leave the source untouched for manual review.
        if let Some(v) = vowel_mark(c) {
            if matches!(c, 'െ'|'േ') && chars.next_if_eq(&'ാ').is_some() {
                out.push('o');
            } else if c == 'െ' && chars.next_if_eq(&'ൗ').is_some() {
                out.push_str("au");
            } else {
                out.push_str(v);
            }
            continue;
        }
        out.push_str(match c {
            'അ'=>"a",'ആ'=>"aa",'ഇ'=>"i",'ഈ'=>"ee",'ഉ'=>"u",'ഊ'=>"oo",
            'ഋ'=>"ri",'എ'=>"e",'ഏ'=>"e",'ഐ'=>"ai",'ഒ'=>"o",'ഓ'=>"o",'ഔ'=>"au",
            'ം'=>"m",'ഃ'=>"h",'ൻ'|'ൺ'=>"n",'ർ'=>"r",'ൽ'|'ൾ'=>"l",'ൿ'=>"k",
            '൦'..='൯'=>{out.push((b'0'+(c as u32-0xd66) as u8) as char);continue;}
            '\u{200c}'|'\u{200d}'=>"",
            _=>{out.push(c);continue;}
        });
    }
    out
}

#[test]
fn mixed_text_keeps_english_terms_and_numbers() {
    assert_eq!(latin("നമുക്ക് next Friday deployment ചെയ്യാം."), "namukku next Friday deployment cheyyaam.");
    assert_eq!(latin("ഇന്ന് TinkerHub 12:30"), "innu TinkerHub 12:30");
    assert_eq!(latin("ഞാൻ മലയാളം"), "njaan malayaalam");
    assert_eq!(latin("ക\u{d46}\u{d3e}"), "ko");
    assert_eq!(latin("കീു കിാ കെി"), "keeu kiaa kei");
}
