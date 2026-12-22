# Translations

English is the source language. The bundled 22-locale set is en, tr, de, fr, es, it, pt-BR, nl, pl, uk, ru, cs, sv, id, ar, hi, ja, ko, zh-CN, zh-TW, vi and th. English is the default and fallback. All current UI keys use the explicit Nuvra gettext context. The localized status vocabulary is in ui/theme.slint and src/status.rs.

Use the gettext template in this folder for Slint labels. Add reviewed translations under LANGUAGE/LC_MESSAGES/nuvra.po. Regenerate the template with slint-tr-extractor when labels change. Check the context and test font coverage, shortcuts, layout and bidirectional text as applicable.
