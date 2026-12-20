import type { Locale } from './content';
import type { SyncProvider } from './platform/sync';
import { syncMessages, type SyncText } from './sync-content';

const oneDrive = {
  zh: { connect: '登录 OneDrive', client: 'Application (client) ID', email: 'OneDrive 账号',
    clientSaved: 'Application ID 已加密保存在本机。填写新的 ID 可更换应用，或清除已保存的 ID。',
    restoreDefault: '清除 Application ID',
    switchResetBody: '清除 Application ID 将退出当前 OneDrive 会话，下次登录需要重新填写。本地学习数据与待上传修改均保留。',
    clientHint: '使用同一 Microsoft Entra 应用的 UUID Application ID。注册个人及工作／学校账号，将 http://localhost/oauth/callback 添加到移动和桌面应用并启用公开客户端流。',
    configHint: '请填写有效的 Microsoft Entra Application ID，并核对桌面公开客户端注册。',
    invalidId: '请填写 UUID 格式的 Microsoft Entra Application ID。', secret: 'OneDrive 桌面公开客户端仅使用 Application ID。',
    admin: '组织管理员尚未允许此应用访问 OneDrive。请让管理员为应用授予应用文件夹权限，再重新登录。',
    large: '此版本的 OneDrive 同步支持不超过 4 MiB 的对象。请保留本地数据，等待支持大对象续传的版本。',
    switchHint: '切换云盘会进入首次连接引导。请选择合并、新建数据集或备份后替换本机数据。',
  },
  en: { connect: 'Sign in with OneDrive', client: 'Application (client) ID', email: 'OneDrive account',
    clientSaved: 'The Application ID is saved securely on this device. Enter a new ID to change apps, or clear the saved ID.',
    restoreDefault: 'Clear Application ID',
    switchResetBody: 'Clearing the Application ID signs out of OneDrive and requires entering it before the next sign-in. Local learning data and pending uploads are kept.',
    clientHint: 'Use the UUID Application ID of the same Microsoft Entra app. Enable personal and work/school accounts, register http://localhost/oauth/callback under Mobile and desktop applications, and allow public client flows.',
    configHint: 'Enter a valid Microsoft Entra Application ID and check the desktop public-client registration.',
    invalidId: 'Enter a UUID Microsoft Entra Application ID.', secret: 'The OneDrive desktop public client uses only an Application ID.',
    admin: 'Your organization has not allowed this app to access OneDrive. Ask an administrator to grant its app-folder permission, then sign in again.',
    large: 'This version supports OneDrive objects up to 4 MiB. Keep your local data until a version with large-object resume is available.',
    switchHint: 'Changing clouds starts first-connect setup. Choose merge, a new dataset, or backup before replacing this device.',
  },
  fr: { connect: 'Se connecter à OneDrive', client: 'Application (client) ID', email: 'Compte OneDrive',
    clientSaved: 'L’Application ID est enregistré de façon chiffrée sur cet appareil. Saisissez un nouvel ID pour changer d’application ou effacez l’ID enregistré.',
    restoreDefault: 'Effacer l’Application ID',
    switchResetBody: 'Effacer l’Application ID déconnecte OneDrive et exige de le saisir avant la prochaine connexion. Les données locales et les modifications en attente sont conservées.',
    clientHint: 'Utilisez l’Application ID UUID de la même application Microsoft Entra. Autorisez les comptes personnels et professionnels/scolaires, ajoutez http://localhost/oauth/callback à Applications mobiles et de bureau et activez les flux de client public.',
    configHint: 'Saisissez un Application ID Microsoft Entra valide et vérifiez l’inscription du client public de bureau.',
    invalidId: 'Saisissez un Application ID Microsoft Entra au format UUID.', secret: 'Le client public OneDrive de bureau utilise uniquement un Application ID.',
    admin: 'Votre organisation n’a pas autorisé cette application à accéder à OneDrive. Demandez à un administrateur d’accorder l’accès au dossier d’application, puis reconnectez-vous.',
    large: 'Cette version prend en charge les objets OneDrive jusqu’à 4 Mio. Conservez vos données locales en attendant une version avec reprise des gros objets.',
    switchHint: 'Changer de cloud ouvre la configuration initiale. Choisissez la fusion, un nouveau jeu de données ou une sauvegarde avant de remplacer cet appareil.',
  },
};

export function providerSyncText(locale: Locale, provider?: SyncProvider): SyncText {
  const text = syncMessages[locale];
  if (provider !== 'onedrive') return text;
  const cloud = oneDrive[locale];
  const replace = (value: string) => value.replaceAll('Google Drive', 'OneDrive').replaceAll('Google', 'Microsoft');
  return { ...text, connect: cloud.connect, client: cloud.client, email: cloud.email,
    unavailable: replace(text.unavailable), reconnect: replace(text.reconnect), configHint: cloud.configHint,
    clientHint: cloud.clientHint, defaultMissingHint: cloud.configHint, customActiveHint: replace(text.customActiveHint),
    clientSaved: cloud.clientSaved, restoreDefault: cloud.restoreDefault, defaultReadyHint: cloud.configHint, authHint: replace(text.authHint),
    switchSaveBody: replace(text.switchSaveBody), switchResetBody: cloud.switchResetBody,
    credentialErrors: { ...text.credentialErrors, missing_client_id: cloud.invalidId, invalid_client_id: cloud.invalidId,
      missing_client_secret: cloud.secret, invalid_client_secret: cloud.secret } };
}

export function providerSyncError(message: string, locale: Locale, provider?: SyncProvider): string {
  const cloud = oneDrive[locale];
  const errors: Readonly<Record<string, string>> = { sync_onedrive_invalid_client_id: cloud.invalidId,
    sync_onedrive_secret_forbidden: cloud.secret, sync_onedrive_admin_consent: cloud.admin,
    sync_onedrive_large_object: cloud.large };
  if (errors[message]) return errors[message];
  if (provider === 'onedrive') return message.replaceAll('Google Drive', 'OneDrive').replaceAll('Google', 'Microsoft');
  return message;
}
export function providerSwitchHint(locale: Locale): string { return oneDrive[locale].switchHint; }
