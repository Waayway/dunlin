package com.vanwaaij.dunlin.ui.routes

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.vanwaaij.dunlin.ui.login.LoginActions
import com.vanwaaij.dunlin.ui.login.LoginScreen
import com.vanwaaij.dunlin.ui.login.LoginViewModel
import com.vanwaaij.dunlin.ui.login.SignInBrowser
import com.vanwaaij.dunlin.ui.login.canCancel

/**
 * The login screen's only wiring: the clipboard, the browser, the snackbar and back.
 *
 * It takes the shell's [LoginViewModel] rather than building one, because that ViewModel is
 * what the shell routes on — a second instance would be a second opinion about whether this
 * app is signed in.
 *
 * Back: while a flow is in progress, back cancels it and lands on the sign-in choices; on
 * the choices themselves back is **not** handled, so the system finishes the Activity. That
 * is the brief's "from login, back exits the app": there is no NavHost in this composition,
 * so there is no half-loaded shell to land on.
 */
@Composable
fun LoginRoute(
    viewModel: LoginViewModel,
    modifier: Modifier = Modifier,
    contentPadding: PaddingValues = PaddingValues(),
    /** The Rust core's failure, when there is one; see [LoginScreen]. */
    coreFailure: String? = null,
    /** Null outside a debug build; see [LoginScreen]. */
    onUseDemoData: (() -> Unit)? = null,
) {
    val state by viewModel.state.collectAsStateWithLifecycle()
    val context = LocalContext.current
    val snackbar = remember { SnackbarHostState() }
    var message by remember { mutableStateOf<String?>(null) }

    LaunchedEffect(message) {
        val text = message ?: return@LaunchedEffect
        snackbar.showSnackbar(text)
        message = null
    }

    BackHandler(enabled = state.canCancel) { viewModel.cancel() }

    val actions = remember(viewModel, context) {
        LoginActions(
            onStartDeviceLogin = viewModel::startDeviceLogin,
            onStartPkceLogin = viewModel::startPkceLogin,
            onSubmitRedirectLink = viewModel::submitRedirectLink,
            onCancel = viewModel::cancel,
            onRetry = viewModel::retry,
            onCopy = { label, text ->
                clipboard(context)?.setPrimaryClip(ClipData.newPlainText(label, text))
                message = "$label copied"
            },
            onOpenUrl = { url -> SignInBrowser.open(context, url) },
            onPasteFromClipboard = {
                clipboard(context)?.primaryClip
                    ?.takeIf { it.itemCount > 0 }
                    ?.getItemAt(0)
                    ?.coerceToText(context)
                    ?.toString()
                    ?.takeIf { it.isNotBlank() }
            },
        )
    }

    Scaffold(
        modifier = modifier,
        snackbarHost = { SnackbarHost(snackbar) },
    ) { padding ->
        LoginScreen(
            state = state,
            actions = actions,
            clock = viewModel::now,
            modifier = Modifier.padding(padding),
            contentPadding = contentPadding,
            coreFailure = coreFailure,
            onUseDemoData = onUseDemoData?.let { handler ->
                {
                    handler()
                    message = "Demo data is on. Close Dunlin and open it again."
                }
            },
        )
    }
}

private fun clipboard(context: Context): ClipboardManager? =
    context.getSystemService(Context.CLIPBOARD_SERVICE) as? ClipboardManager
