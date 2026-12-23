/** Sign-in in two steps, as the API gives it to both apps. */
export interface TwoFactorStatus {
  available: boolean
  enabled: boolean
  recoveryCodesLeft: number
  required: boolean
}

export const MY_TWO_FACTOR = 'query MyTwoFactor { myTwoFactor { available enabled recoveryCodesLeft required } }'
export const START_TWO_FACTOR = 'mutation StartTwoFactor($p: String!) { startTwoFactor(password: $p) { secret uri } }'
export const CONFIRM_TWO_FACTOR = 'mutation ConfirmTwoFactor($c: String!) { confirmTwoFactor(code: $c) }'
export const RENEW_RECOVERY_CODES = 'mutation RenewRecoveryCodes($p: String!, $c: String!) { renewRecoveryCodes(password: $p, code: $c) }'
export const DISABLE_TWO_FACTOR = 'mutation DisableTwoFactor($p: String!, $c: String!) { disableTwoFactor(password: $p, code: $c) }'
