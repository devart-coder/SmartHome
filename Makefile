watch_run:
	ESP_IDF_SDKCONFIG_DEFAULTS=$(CURDIR)/SmartWatch/sdkconfig.defaults cargo run --release -p smart_watch

display_run:
	ESP_IDF_SDKCONFIG_DEFAULTS=$(CURDIR)/Display/sdkconfig.defaults cargo run --release -p display

light_run:
	ESP_IDF_SDKCONFIG_DEFAULTS=$(CURDIR)/LightControll/sdkconfig.defaults cargo run --release -p light_controll
