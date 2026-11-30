package com.vanwaaij.dunlin.ui.login

import androidx.compose.runtime.Immutable

/**
 * What the login screen can ask for, as one object. Bundled the way `PlayerActions` is, so
 * the panels take one stable parameter instead of eight lambdas and a recomposition of the
 * route does not hand every panel eight fresh arguments.
 */
@Immutable
data class LoginActions(
    val onStartDeviceLogin: () -> Unit,
    val onStartPkceLogin: () -> Unit,
    val onSubmitRedirectLink: (String) -> Unit,
    val onCancel: () -> Unit,
    val onRetry: (LoginFlow) -> Unit,
    /** Puts text on the clipboard and says so in the snackbar. */
    val onCopy: (label: String, text: String) -> Unit,
    /** Opens a sign-in page; false when nothing on the phone could. */
    val onOpenUrl: (String) -> Boolean,
    /** Reads the clipboard for the paste button; null when it holds no text. */
    val onPasteFromClipboard: () -> String?,
)
