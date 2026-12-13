package main

import "testing"

func TestGreetingUsesProvidedName(t *testing.T) {
	if got, want := greeting([]string{"Ada", "Lovelace"}), "Welcome, Ada Lovelace!"; got != want {
		t.Fatalf("greeting() = %q, want %q", got, want)
	}
}

func TestGreetingUsesDefaultName(t *testing.T) {
	if got, want := greeting([]string{"  "}), "Welcome, developer!"; got != want {
		t.Fatalf("greeting() = %q, want %q", got, want)
	}
}
