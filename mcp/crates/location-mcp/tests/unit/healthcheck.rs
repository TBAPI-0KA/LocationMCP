use location_mcp::healthcheck::connect_address;

fn connect_to(bind: &str) -> String {
	connect_address(bind.parse().unwrap()).to_string()
}

#[test]
fn maps_unspecified_addresses_to_loopback() {
	assert_eq!(connect_to("0.0.0.0:43261"), "127.0.0.1:43261");
	assert_eq!(connect_to("[::]:43261"), "[::1]:43261");
}

#[test]
fn keeps_specific_addresses() {
	assert_eq!(connect_to("127.0.0.1:43261"), "127.0.0.1:43261");
	assert_eq!(connect_to("192.168.1.5:43261"), "192.168.1.5:43261");
}
