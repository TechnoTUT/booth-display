package plmux

import (
	"context"
	"net/http"
	"net/http/httptest"
	"testing"
	"time"

	"github.com/gorilla/websocket"
)

func TestWebSocketURL(t *testing.T) {
	for in, want := range map[string]string{
		"http://plmux:8080":      "ws://plmux:8080/ws",
		"http://plmux:8080/":     "ws://plmux:8080/ws",
		"https://example.com/p/": "wss://example.com/p/ws",
		"ws://10.0.0.2:8080":     "ws://10.0.0.2:8080/ws",
	} {
		got, err := WebSocketURL(in)
		if err != nil || got != want {
			t.Errorf("WebSocketURL(%q) = %q, %v; want %q", in, got, err, want)
		}
	}
	for _, in := range []string{"", "plmux:8080", "ftp://x"} {
		if got, err := WebSocketURL(in); err == nil {
			t.Errorf("WebSocketURL(%q) = %q; want an error", in, got)
		}
	}
}

func TestStateBPM(t *testing.T) {
	one := 1
	for name, c := range map[string]struct {
		s    state
		want float64
	}{
		"master":     {state{true, &one, 128.5}, 128.5},
		"no master":  {state{true, nil, 128.5}, 0},
		"offline":    {state{false, &one, 128.5}, 0},
		"zero tempo": {state{true, &one, 0}, 0},
	} {
		if got := c.s.bpm(); got != c.want {
			t.Errorf("%s: bpm = %v, want %v", name, got, c.want)
		}
	}
}

func TestRunFollowsTheTempoMaster(t *testing.T) {
	up := websocket.Upgrader{}
	send := make(chan string)
	srv := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if r.URL.Path != "/ws" {
			http.NotFound(w, r)
			return
		}
		c, err := up.Upgrade(w, r, nil)
		if err != nil {
			return
		}
		defer c.Close()
		for msg := range send {
			if msg == "close" {
				return
			}
			_ = c.WriteMessage(websocket.TextMessage, []byte(msg))
		}
	}))
	defer srv.Close()

	got := make(chan float64, 16)
	ctx, cancel := context.WithCancel(context.Background())
	defer cancel()
	go Run(ctx, srv.URL, func(v float64) { got <- v })

	expect := func(want float64) {
		t.Helper()
		select {
		case v := <-got:
			if v != want {
				t.Fatalf("bpm = %v, want %v", v, want)
			}
		case <-time.After(3 * time.Second):
			t.Fatalf("no BPM update, want %v", want)
		}
	}
	send <- `{"type":"beat","data":{}}`
	send <- `{"type":"state","data":{"djLinkOnline":true,"masterPlayer":2,"masterBpm":127.99}}`
	expect(127.99)
	send <- `{"type":"state","data":{"djLinkOnline":true,"masterPlayer":2,"masterBpm":127.99}}` // unchanged
	send <- `{"type":"state","data":{"djLinkOnline":true,"masterPlayer":null,"masterBpm":0}}`
	expect(0)
	send <- `{"type":"state","data":{"djLinkOnline":true,"masterPlayer":1,"masterBpm":140}}`
	expect(140)
	send <- "close" // the connection drops: no BPM
	expect(0)
}
