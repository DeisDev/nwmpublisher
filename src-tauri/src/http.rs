use std::time::Duration;

use ureq::{
	config::Config,
	tls::{RootCerts, TlsConfig, TlsProvider},
	Agent,
};

pub fn agent(timeout: Duration) -> Agent {
	Config::builder()
		.timeout_global(Some(timeout))
		// The bundled default roots miss certificate chains that the system trusts.
		.tls_config(
			TlsConfig::builder()
				.provider(TlsProvider::NativeTls)
				.root_certs(RootCerts::PlatformVerifier)
				.build(),
		)
		.build()
		.new_agent()
}
