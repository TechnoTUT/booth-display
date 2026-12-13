// Package plmux follows the tempo master of a plmux server
// (https://github.com/TechnoTUT/plmux) over its /ws WebSocket, to show its BPM
// on the train display.
package plmux

import (
	"context"
	"encoding/json"
	"fmt"
	"log"
	"math"
	"net/url"
	"strings"
	"time"

	"github.com/gorilla/websocket"
)

const (
	minBackoff = time.Second
	maxBackoff = 10 * time.Second
	// A plmux that sends nothing for this long is treated as gone. It pushes
	// state up to 10 times a second, and at least once on connect.
	readTimeout = 15 * time.Second
)

// message is a plmux WebSocket message. Only "state" is used here.
type message struct {
	Type string          `json:"type"`
	Data json.RawMessage `json:"data"`
}

// state is the part of plmux's /api/state this package reads.
type state struct {
	DJLinkOnline bool    `json:"djLinkOnline"`
	MasterPlayer *int    `json:"masterPlayer"`
	MasterBPM    float64 `json:"masterBpm"`
}

// bpm is the effective tempo (pitch included) of the tempo master deck, or 0
// when DJ Link is offline or no deck is master.
func (s state) bpm() float64 {
	if !s.DJLinkOnline || s.MasterPlayer == nil || s.MasterBPM <= 0 || math.IsNaN(s.MasterBPM) {
		return 0
	}
	return s.MasterBPM
}

// WebSocketURL turns the base URL of plmux ("http://host:8080") into its
// WebSocket endpoint.
func WebSocketURL(base string) (string, error) {
	u, err := url.Parse(strings.TrimSpace(base))
	if err != nil || u.Host == "" {
		return "", fmt.Errorf("invalid plmux URL %q", base)
	}
	switch u.Scheme {
	case "http", "ws":
		u.Scheme = "ws"
	case "https", "wss":
		u.Scheme = "wss"
	default:
		return "", fmt.Errorf("plmux URL %q must start with http:// or https://", base)
	}
	u.Path = strings.TrimRight(u.Path, "/") + "/ws"
	return u.String(), nil
}

// Run connects to plmux at base and calls set with the BPM of the tempo master
// each time it changes, and with 0 when there is none or plmux cannot be
// reached. It reconnects until ctx is done.
func Run(ctx context.Context, base string, set func(bpm float64)) error {
	endpoint, err := WebSocketURL(base)
	if err != nil {
		return err
	}
	backoff := minBackoff
	last := math.NaN()
	publish := func(v float64) {
		if v != last {
			last = v
			set(v)
		}
	}
	for ctx.Err() == nil {
		connected, err := follow(ctx, endpoint, publish)
		publish(0)
		if ctx.Err() != nil {
			break
		}
		if connected {
			backoff = minBackoff
		}
		log.Printf("[plmux] %v; retrying in %s", err, backoff)
		select {
		case <-ctx.Done():
		case <-time.After(backoff):
		}
		backoff = min(backoff*2, maxBackoff)
	}
	return ctx.Err()
}

// follow reads one connection until it fails.
func follow(ctx context.Context, endpoint string, publish func(float64)) (connected bool, err error) {
	dialer := websocket.Dialer{HandshakeTimeout: 5 * time.Second}
	conn, _, err := dialer.DialContext(ctx, endpoint, nil)
	if err != nil {
		return false, err
	}
	defer conn.Close()
	go func() { // unblocks the read below
		<-ctx.Done()
		conn.Close()
	}()
	log.Printf("[plmux] connected to %s", endpoint)
	for {
		_ = conn.SetReadDeadline(time.Now().Add(readTimeout))
		_, data, err := conn.ReadMessage()
		if err != nil {
			return true, err
		}
		var m message
		if json.Unmarshal(data, &m) != nil || m.Type != "state" {
			continue
		}
		var s state
		if json.Unmarshal(m.Data, &s) != nil {
			continue
		}
		// Hundredths are what plmux reports; ignore anything finer.
		publish(math.Round(s.bpm()*100) / 100)
	}
}
