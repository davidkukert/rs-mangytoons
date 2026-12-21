/**
 * Stylelint config of the design system itself: the app rules plus the
 * spacing scale (every padding/margin/gap uses --space-* tokens).
 * Run from apps/reader-web (`npm run lint:css`) with --config-basedir there.
 * tokens.css and fonts.css, where raw values live, disable the value rules.
 */
import shared, { tokenValues } from './stylelint.shared.mjs'

const SPACING = /^(?:(?:0|auto|-?var\(--[\w-]+\)|calc\(.*var\(--.*\)|env\([\w-]+\))\s*)+$/

export default {
  ...shared,
  rules: {
    ...shared.rules,
    'declaration-property-value-allowed-list': {
      ...tokenValues,
      '/^(padding|margin|gap|row-gap|column-gap)(-(top|right|bottom|left|block|inline)(-(start|end))?)?$/': [SPACING, '-1px'],
    },
  },
}
