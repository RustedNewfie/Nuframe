import test from 'node:test';
import assert from 'node:assert/strict';
import { LANGUAGES, getTranslations } from './i18n';
import { LOCALES_A } from './localesA';
import { LOCALES_B } from './localesB';

test('all 44 preview languages have unique codes, native names, and full localized bundles', () => {
  assert.equal(LANGUAGES.length, 44);
  const codes = new Set<string>();
  const names = new Set<string>();
  const en = getTranslations('en');
  const enKeys = Object.keys(en) as Array<keyof typeof en>;
  const allOverrides = { ...LOCALES_A, ...LOCALES_B };

  for (const lang of LANGUAGES) {
    assert.equal(codes.has(lang.code), false, `duplicate code: ${lang.code}`);
    assert.equal(names.has(lang.nativeName), false, `duplicate nativeName: ${lang.nativeName}`);
    codes.add(lang.code);
    names.add(lang.nativeName);

    const tr = getTranslations(lang.code);
    assert.equal(tr.label_made_with.includes('♥'), true, `missing heart for ${lang.code}`);

    for (const key of enKeys) {
      assert.ok(tr[key].trim().length > 0, `empty ${key} for ${lang.code}`);
    }

    if (lang.code !== 'en') {
      const override = allOverrides[lang.code];
      assert.ok(override, `missing override bundle for ${lang.code}`);
      for (const key of enKeys) {
        assert.ok(
          key in override && String(override[key]).trim().length > 0,
          `missing override key ${key} for ${lang.code}`,
        );
      }
      assert.notEqual(tr.btn_add_comics, en.btn_add_comics, `untranslated btn_add_comics: ${lang.code}`);
      assert.notEqual(tr.btn_convert, en.btn_convert, `untranslated btn_convert: ${lang.code}`);
      assert.notEqual(tr.tooltip_preview, en.tooltip_preview, `untranslated tooltip_preview: ${lang.code}`);
      assert.notEqual(tr.theme_light_label, en.theme_light_label, `untranslated theme_light_label: ${lang.code}`);
      assert.notEqual(tr.appearance_desc, en.appearance_desc, `untranslated appearance_desc: ${lang.code}`);
      assert.notEqual(tr.btn_clear_filter, en.btn_clear_filter, `untranslated btn_clear_filter: ${lang.code}`);
      assert.notEqual(tr.about_description, en.about_description, `untranslated about_description: ${lang.code}`);
      assert.notEqual(tr.about_star_text, en.about_star_text, `untranslated about_star_text: ${lang.code}`);
      assert.notEqual(tr.btn_star_github, en.btn_star_github, `untranslated btn_star_github: ${lang.code}`);
    }

    for (const key of [
      'btn_undo_restore',
      'notice_duplicate_files',
      'notice_unsupported_count',
    ] as const) {
      assert.ok(tr[key].includes('{count}'), `missing {count} in ${key} for ${lang.code}`);
    }

    for (const key of [
      'err_width_number',
      'err_height_number',
      'err_width_range',
      'err_height_range',
    ] as const) {
      assert.ok(tr[key].includes('{min}'), `missing {min} in ${key} for ${lang.code}`);
      assert.ok(tr[key].includes('{max}'), `missing {max} in ${key} for ${lang.code}`);
    }
  }
});
