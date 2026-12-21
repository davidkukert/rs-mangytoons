/**
 * Stylelint rules for the apps (each app's stylelint.config.mjs re-exports
 * this; configs resolve from the app's node_modules).
 *
 * Raw colors, radii, shadows, fonts and z-indexes are only allowed in
 * packages/ui/app/assets/css/tokens.css.
 */
const TOKEN = /var\(--/

export const tokenValues = {
  '/^border-radius$|^border-(top|bottom)-(left|right)-radius$/': [TOKEN, '0', 'inherit'],
  'box-shadow': [TOKEN, 'none'],
  'font-family': [TOKEN, 'inherit'],
  'z-index': [TOKEN, '0', '-1', 'auto'],
}

export default {
  extends: ['stylelint-config-recommended-vue'],
  rules: {
    'color-no-hex': true,
    'color-named': 'never',
    'function-disallowed-list': ['rgb', 'rgba', 'hsl', 'hsla', 'hwb', 'lab', 'lch', 'oklab', 'oklch'],
    'declaration-property-value-allowed-list': tokenValues,
  },
}
