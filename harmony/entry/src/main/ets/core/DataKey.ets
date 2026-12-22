import { huks } from '@kit.UniversalKeystoreKit';
import { cryptoFramework } from '@kit.CryptoArchitectureKit';
import { preferences } from '@kit.ArkData';
import { util } from '@kit.ArkTS';
import { common } from '@kit.AbilityKit';

/**
 * The key that encrypts the account, password, API keys and saved cookies: 256 random bits, kept in
 * the app's preferences wrapped (AES-GCM) by a key that never leaves the system's key store.
 */
const ALIAS = 'lumi_data_key_wrap';
const STORE = 'secure';
const ENTRY = 'data_key';
const NONCE = 12;
const TAG = 16;
/** Associated data of the seal ("lumi"); some versions of the key store insist on having it. */
const CONTEXT = new Uint8Array([108, 117, 109, 105]);

function param(tag: huks.HuksTag, value: number | Uint8Array): huks.HuksParam {
  return { tag: tag, value: value };
}

function cipherOptions(purpose: number, nonce: Uint8Array, data: Uint8Array): huks.HuksOptions {
  return {
    properties: [
      param(huks.HuksTag.HUKS_TAG_ALGORITHM, huks.HuksKeyAlg.HUKS_ALG_AES),
      param(huks.HuksTag.HUKS_TAG_KEY_SIZE, huks.HuksKeySize.HUKS_AES_KEY_SIZE_256),
      param(huks.HuksTag.HUKS_TAG_PURPOSE, purpose),
      param(huks.HuksTag.HUKS_TAG_PADDING, huks.HuksKeyPadding.HUKS_PADDING_NONE),
      param(huks.HuksTag.HUKS_TAG_BLOCK_MODE, huks.HuksCipherMode.HUKS_MODE_GCM),
      param(huks.HuksTag.HUKS_TAG_ASSOCIATED_DATA, CONTEXT),
      param(huks.HuksTag.HUKS_TAG_NONCE, nonce)
    ],
    inData: data
  };
}

async function crypt(options: huks.HuksOptions): Promise<Uint8Array> {
  const session = await huks.initSession(ALIAS, options);
  const result = await huks.finishSession(session.handle, options);
  if (result.outData === undefined) {
    throw new Error('empty answer');
  }
  return result.outData;
}

async function makeWrappingKey(): Promise<void> {
  await huks.generateKeyItem(ALIAS, {
    properties: [
      param(huks.HuksTag.HUKS_TAG_ALGORITHM, huks.HuksKeyAlg.HUKS_ALG_AES),
      param(huks.HuksTag.HUKS_TAG_KEY_SIZE, huks.HuksKeySize.HUKS_AES_KEY_SIZE_256),
      param(huks.HuksTag.HUKS_TAG_PURPOSE,
        huks.HuksKeyPurpose.HUKS_KEY_PURPOSE_ENCRYPT | huks.HuksKeyPurpose.HUKS_KEY_PURPOSE_DECRYPT),
      param(huks.HuksTag.HUKS_TAG_PADDING, huks.HuksKeyPadding.HUKS_PADDING_NONE),
      param(huks.HuksTag.HUKS_TAG_BLOCK_MODE, huks.HuksCipherMode.HUKS_MODE_GCM)
    ]
  });
}

function hex(bytes: Uint8Array): string {
  let out = '';
  bytes.forEach((b: number) => {
    out += b.toString(16).padStart(2, '0');
  });
  return out;
}

function random(n: number): Uint8Array {
  return cryptoFramework.createRandom().generateRandomSync(n).data;
}

/**
 * The data key as hex. An existing one that cannot be unwrapped is an error: a new key in its place
 * would make the saved account unreadable for good.
 */
export async function dataKey(ctx: common.Context): Promise<string> {
  const store = await preferences.getPreferences(ctx, STORE);
  const saved = store.getSync(ENTRY, '') as string;
  if (saved.length > 0) {
    const raw = new util.Base64Helper().decodeSync(saved);
    const options = cipherOptions(huks.HuksKeyPurpose.HUKS_KEY_PURPOSE_DECRYPT, raw.slice(0, NONCE),
      raw.slice(NONCE, raw.length - TAG));
    options.properties?.push(param(huks.HuksTag.HUKS_TAG_AE_TAG, raw.slice(raw.length - TAG)));
    return hex(await crypt(options));
  }
  await makeWrappingKey();
  const key = random(32);
  const nonce = random(NONCE);
  const sealed = await crypt(cipherOptions(huks.HuksKeyPurpose.HUKS_KEY_PURPOSE_ENCRYPT, nonce, key));
  const all = new Uint8Array(NONCE + sealed.length);
  all.set(nonce, 0);
  all.set(sealed, NONCE);
  store.putSync(ENTRY, new util.Base64Helper().encodeToStringSync(all));
  await store.flush();
  return hex(key);
}
